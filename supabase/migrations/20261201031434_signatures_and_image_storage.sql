create table public.signatures (
  user_id uuid primary key default auth.uid() references auth.users (id) on delete cascade,
  config jsonb not null check (jsonb_typeof(config) = 'object' and pg_column_size(config) < 1048576),
  updated_at timestamptz not null default now()
);
alter table public.signatures enable row level security;
revoke all on public.signatures from anon, authenticated;
grant select, insert, update, delete on public.signatures to authenticated;

create policy "own signature: select" on public.signatures for select to authenticated
  using ((select auth.uid()) = user_id);
create policy "own signature: insert" on public.signatures for insert to authenticated
  with check ((select auth.uid()) = user_id);
create policy "own signature: update" on public.signatures for update to authenticated
  using ((select auth.uid()) = user_id) with check ((select auth.uid()) = user_id);
create policy "own signature: delete" on public.signatures for delete to authenticated
  using ((select auth.uid()) = user_id);

-- Public-read: Gmail must fetch images without credentials. No listing policy
-- for others, and object names contain a random UUID.
insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
values ('signature-images', 'signature-images', true, 2097152, array['image/png','image/jpeg']);

create policy "own images: select" on storage.objects for select to authenticated
  using (bucket_id = 'signature-images' and (storage.foldername(name))[1] = (select auth.uid())::text);
create policy "own images: insert" on storage.objects for insert to authenticated
  with check (bucket_id = 'signature-images' and (storage.foldername(name))[1] = (select auth.uid())::text);
create policy "own images: delete" on storage.objects for delete to authenticated
  using (bucket_id = 'signature-images' and (storage.foldername(name))[1] = (select auth.uid())::text);
