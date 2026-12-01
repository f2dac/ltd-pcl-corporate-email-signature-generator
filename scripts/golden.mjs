// One-off porting aid (not needed to build): runs the ORIGINAL JavaScript
// builder and writes src/presets.rs plus golden HTML for the Rust parity tests.
//   node scripts/golden.mjs path/to/signature-generator.html
import fs from 'node:fs';

const src = fs.readFileSync(process.argv[2], 'utf8');
const between = (a, b) => src.slice(src.indexOf(a), src.indexOf(b));
const code =
  between('const esc =', 'const onServer') +
  between('const DISC =', '(function fillTemplateSelect') +
  between('const FONTS =', 'const absolutize').replace(/\/\*[^*]*$/, '');
const make = new Function('$', 'imgs', code + '\nreturn { PRESETS, buildSignature };');

const full = {
  closing: 'Best Regards,', name: 'Jane "J" <Doe> & Co', title: 'Lead Engineer', phone: '+66 2-000-0000',
  email: 'jane@example.com', website: 'https://example.com/', facebook: 'https://facebook.com/example',
  linkedin: 'https://linkedin.com/in/example', coTh: 'บริษัท ตัวอย่าง จำกัด', coEn: 'EXAMPLE CO., LTD.',
  taxId: '0000000000000', address: '1 Example Rd\nBangkok', coPhone: '02-000-0000', coEmail: 'sales@example.com',
};
const blank = Object.fromEntries(Object.keys(full).map(k => [k, '']));
const images = { sign: 'https://example.com/s.png', photo: 'https://example.com/p.jpg', logo: 'https://example.com/l.png' };
const none = { sign: '', photo: '', logo: '' };
const variants = { full: [full, images], noimg: [full, none], blank: [{ ...blank, name: 'Solo' }, images] };

const cases = [];
let presets;
for (const [variant, [fields, imgs]] of Object.entries(variants)) {
  let els = {};
  const api = make(id => els[id], imgs);
  presets = api.PRESETS;
  for (const p of presets) {
    const v = { ...fields, template: p.id, accent: p.A, gold: p.G, font: p.font, photoShape: p.shape,
      photoSize: '120', tagline: p.tag || '', cta: p.cta || '', disclaimer: p.disc || '' };
    els = Object.fromEntries(Object.entries(v).map(([k, value]) => [k, { value }]));
    cases.push({ id: p.id, variant, html: api.buildSignature() });
  }
}
fs.mkdirSync('tests', { recursive: true });
fs.writeFileSync('tests/golden.json', JSON.stringify({ full, images, cases }, null, 1));

const q = s => JSON.stringify(s || '');
fs.writeFileSync('src/presets.rs', `//! Template presets, generated from the original page by scripts/golden.mjs.

pub struct Preset {
    pub group: &'static str,
    pub id: &'static str,
    pub name: &'static str,
    pub layout: &'static str,
    pub accent: &'static str,
    pub gold: &'static str,
    pub font: &'static str,
    pub shape: &'static str,
    pub tagline: &'static str,
    pub cta: &'static str,
    pub disclaimer: &'static str,
}

#[rustfmt::skip]
pub static PRESETS: &[Preset] = &[
${presets.map(p => `    Preset { group: ${q(p.g)}, id: ${q(p.id)}, name: ${q(p.name)}, layout: ${q(p.layout)}, accent: ${q(p.A)}, gold: ${q(p.G)}, font: ${q(p.font)}, shape: ${q(p.shape)}, tagline: ${q(p.tag)}, cta: ${q(p.cta)}, disclaimer: ${q(p.disc)} },`).join('\n')}
];
`);
console.log(presets.length, 'presets,', cases.length, 'golden cases');
