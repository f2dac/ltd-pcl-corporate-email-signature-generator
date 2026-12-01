# Corporate Email Signature Generator

Leptos (Rust → WebAssembly) app that builds Gmail-safe HTML signatures from 33
templates. Static site on GitHub Pages; Supabase provides Google sign-in, saved
signatures and public image links. No Node.js in the build.

Live: https://f2dac.github.io/ltd-pcl-corporate-email-signature-generator/

## Enable Google sign-in (once, by the project owner)

1. [Google Cloud → Credentials](https://console.cloud.google.com/apis/credentials):
   create an OAuth client of type **Web application** with redirect URI
   `https://hedpvqtvuwfsfbgnvhpf.supabase.co/auth/v1/callback`.
2. [Supabase → Auth → Providers](https://supabase.com/dashboard/project/hedpvqtvuwfsfbgnvhpf/auth/providers):
   enable **Google** and paste the client ID and secret. Turn **Email** off so Google is the only way in.
3. [Supabase → Auth → URL configuration](https://supabase.com/dashboard/project/hedpvqtvuwfsfbgnvhpf/auth/url-configuration):
   set Site URL and a Redirect URL to the live address above.
4. In Google's OAuth consent screen, publish the app (in Testing, only listed test users can sign in).

The generator works without signing in; signing in adds Save/Load and image hosting.

## Develop

Needs Rust, the `wasm32-unknown-unknown` target and [Trunk](https://trunkrs.dev).

```sh
cargo test      # core logic, byte-for-byte parity with the original page
trunk serve     # http://localhost:8080
```

`SUPABASE_URL` and `SUPABASE_PUBLISHABLE_KEY` override the backend at build time.
The publishable key is meant to be public: row-level security restricts every
row and upload to its owner.

## Layout

- `src/html_builder.rs`, `models.rs`, `pixels.rs`, `pkce.rs`: pure Rust, natively tested
- `src/app.rs`, `components/`, `canvas_utils.rs`, `supabase.rs`: browser code
- `tests/golden.json`: output of the original JavaScript (`scripts/golden.mjs`)
- `supabase/migrations`: table, storage bucket and access policies

Images hosted for signatures are at unlisted but public URLs, because Gmail must
be able to load them. That includes handwritten signatures.

Every push to `main` is linted, tested, built and deployed; pull requests run the
same checks without deploying.
