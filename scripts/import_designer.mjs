// Takes the templates, artwork and lettering fonts over from the Engraving Designer page:
//     node scripts/import_designer.mjs Form-and-Fold-Engraving-Designer.html
// Writes clipart/designer.json (templates), clipart/designer.tsv (artwork, like icons.tsv) and assets/fonts/*.ttf.
import {readFileSync, writeFileSync, mkdirSync} from 'node:fs';
import {brotliDecompressSync} from 'node:zlib';
import {fileURLToPath} from 'node:url';
import vm from 'node:vm';

const root = fileURLToPath(new URL('..', import.meta.url));
const page = readFileSync(process.argv[2], 'utf8');
const scripts = [...page.matchAll(/<script(?![^>]*json)[^>]*>(.*?)<\/script>/gs)].map(m => m[1]);
const pick = text => scripts.find(s => s.includes(text)) ?? (() => { throw Error('Not found in the page: ' + text); })();

// The page's own data scripts only fill two globals. Only use a page you trust: `vm` does not shut a script in.
const box = vm.createContext({});
for (const text of ['globalThis.OfflineEngravingIcons=', 'globalThis.OfflineStudioArt=']) vm.runInContext(pick(text), box, {timeout: 5000});
const icons = JSON.parse(vm.runInContext('JSON.stringify(OfflineEngravingIcons)', box));
const library = JSON.parse(vm.runInContext('JSON.stringify(OfflineStudioArt.library)', box));

const fontScript = pick('const embeddedFonts=');
const faces = JSON.parse(fontScript.match(/const faces = (\{.*?\});\n/s)[1]);
const files = Object.fromEntries([...fontScript.matchAll(/"([\w-]+\.woff2)":"data:font\/woff2;base64,([^"]+)"/g)].map(m => [m[1], Buffer.from(m[2], 'base64')]));

// ---------------------------------------------------------------- fonts: WOFF2 to TrueType

const TAGS = ('cmap head hhea hmtx maxp name OS/2 post cvt  fpgm glyf loca prep CFF  VORG EBDT EBLC gasp hdmx kern LTSH PCLT VDMX vhea vmtx BASE GDEF GPOS GSUB EBSC JSTF MATH CBDT CBLC COLR CPAL SVG  sbix acnt avar bdat bloc bsln cvar fdsc feat fmtx fvar gvar hsty just lcar mort morx opbd prop trak Zapf Silf Glat Gloc Feat Sill').match(/.{4} ?/g).map(t => t.slice(0, 4));
// Hinting is for screens; a laser does not need it.
const DROP = new Set(['fpgm', 'prep', 'cvt ', 'gasp', 'hdmx', 'VDMX', 'LTSH', 'DSIG', 'Silf', 'Glat', 'Gloc', 'Feat', 'Sill', 'FFTM']);

class Reader {
  constructor(b, at = 0) { this.b = b; this.at = at; }
  u8() { return this.b[this.at++]; }
  u16() { this.at += 2; return this.b.readUInt16BE(this.at - 2); }
  i16() { this.at += 2; return this.b.readInt16BE(this.at - 2); }
  u32() { this.at += 4; return this.b.readUInt32BE(this.at - 4); }
  take(n) { this.at += n; return this.b.subarray(this.at - n, this.at); }
  base128() { let v = 0; for (;;) { const c = this.u8(); v = v * 128 + (c & 127); if (!(c & 128)) return v; } }
  short255() { const c = this.u8(); return c === 253 ? this.u16() : c === 255 ? this.u8() + 253 : c === 254 ? this.u8() + 506 : c; }
}
const i16s = v => { const b = Buffer.alloc(v.length * 2); v.forEach((n, i) => b.writeUInt16BE(n & 0xffff, i * 2)); return b; };

function glyphs(data) {
  const r = new Reader(data);
  r.u16();
  const options = r.u16(), count = r.u16();
  r.u16();
  const sizes = Array.from({length: 7}, () => r.u32());
  const [contours, points, flags, coords, composite, boxes, code] = sizes.map(n => new Reader(r.take(n)));
  if (options & 1) r.take((count + 7) >> 3);
  const bitmap = boxes.take(4 * ((count + 31) >> 5));
  const out = [], left = [];
  for (let g = 0; g < count; g++) {
    const n = contours.i16();
    const given = bitmap[g >> 3] & (0x80 >> (g & 7)) ? [boxes.i16(), boxes.i16(), boxes.i16(), boxes.i16()] : null;
    if (n === 0) { out.push(Buffer.alloc(0)); left.push(0); continue; }
    let bbox = given, body;
    if (n < 0) {
      const parts = [];
      let instructed = false, f;
      do {
        f = composite.b.readUInt16BE(composite.at);
        const size = 4 + (f & 1 ? 4 : 2) + (f & 8 ? 2 : f & 0x40 ? 4 : f & 0x80 ? 8 : 0);
        const part = Buffer.from(composite.take(size));
        instructed ||= !!(f & 0x100);
        part.writeUInt16BE(f & ~0x100, 0);
        parts.push(part);
      } while (f & 0x20);
      if (instructed) code.take(coords.short255());
      body = Buffer.concat(parts);
    } else {
      const ends = [], pts = [];
      let total = 0;
      for (let i = 0; i < n; i++) ends.push((total += points.short255()) - 1);
      let x = 0, y = 0;
      for (let i = 0; i < total; i++) {
        const raw = flags.u8(), f = raw & 127, d = coords.take(f < 84 ? 1 : f < 120 ? 2 : f < 124 ? 3 : 4);
        const sign = (bit, v) => bit & 1 ? v : -v;
        let dx, dy;
        if (f < 10) { dx = 0; dy = sign(f, ((f & 14) << 7) + d[0]); }
        else if (f < 20) { dx = sign(f, (((f - 10) & 14) << 7) + d[0]); dy = 0; }
        else if (f < 84) { const b = f - 20; dx = sign(f, 1 + (b & 0x30) + (d[0] >> 4)); dy = sign(f >> 1, 1 + ((b & 0x0c) << 2) + (d[0] & 15)); }
        else if (f < 120) { const b = f - 84; dx = sign(f, 1 + (Math.floor(b / 12) << 8) + d[0]); dy = sign(f >> 1, 1 + (((b % 12) >> 2) << 8) + d[1]); }
        else if (f < 124) { dx = sign(f, (d[0] << 4) + (d[1] >> 4)); dy = sign(f >> 1, ((d[1] & 15) << 8) + d[2]); }
        else { dx = sign(f, (d[0] << 8) + d[1]); dy = sign(f >> 1, (d[2] << 8) + d[3]); }
        x += dx; y += dy;
        pts.push([x, y, !(raw >> 7), dx, dy]);
      }
      code.take(coords.short255());
      const xs = pts.map(q => q[0]), ys = pts.map(q => q[1]);
      bbox ??= [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
      const small = v => v !== 0 && Math.abs(v) < 256;
      const enc = i => Buffer.concat(pts.map(q => q[i] === 0 ? Buffer.alloc(0) : small(q[i]) ? Buffer.from([Math.abs(q[i])]) : i16s([q[i]])));
      const flag = q => (q[2] ? 1 : 0) | (small(q[3]) ? 2 | (q[3] > 0 ? 16 : 0) : q[3] === 0 ? 16 : 0) | (small(q[4]) ? 4 | (q[4] > 0 ? 32 : 0) : q[4] === 0 ? 32 : 0);
      body = Buffer.concat([i16s([...ends, 0]), Buffer.from(pts.map(flag)), enc(3), enc(4)]);
    }
    const all = Buffer.concat([i16s([n, ...bbox]), body]);
    out.push(all.length % 4 ? Buffer.concat([all, Buffer.alloc(4 - all.length % 4)]) : all);
    left.push(bbox[0]);
  }
  const loca = Buffer.alloc((count + 1) * 4);
  let at = 0;
  out.forEach((b, i) => { loca.writeUInt32BE(at, i * 4); at += b.length; });
  loca.writeUInt32BE(at, count * 4);
  return {glyf: Buffer.concat(out), loca, left};
}

function toTtf(woff) {
  const r = new Reader(woff);
  if (r.u32() !== 0x774f4632) throw Error('Not a WOFF2 font');
  const flavor = r.u32();
  r.u32();
  const count = r.u16();
  r.take(6);
  const packed = r.u32();
  r.take(24);
  const list = Array.from({length: count}, () => {
    const f = r.u8(), tag = (f & 63) === 63 ? r.take(4).toString('latin1') : TAGS[f & 63], version = f >> 6;
    const size = r.base128(), changed = tag === 'glyf' || tag === 'loca' ? version !== 3 : version !== 0;
    return {tag, changed, length: changed ? r.base128() : size};
  });
  const data = new Reader(brotliDecompressSync(r.take(packed)));
  const t = {}, changed = {};
  for (const q of list) { t[q.tag] = data.take(q.length); changed[q.tag] = q.changed; }
  if (changed.glyf) {
    const g = glyphs(t.glyf);
    t.glyf = g.glyf; t.loca = g.loca;
    t.head = Buffer.from(t.head);
    t.head.writeInt16BE(1, 50);
    if (changed.hmtx) {
      const h = new Reader(t.hmtx), f = h.u8(), wide = t.hhea.readUInt16BE(34);
      const advance = Array.from({length: wide}, () => h.u16());
      const side = g.left.map((x, i) => (i < wide ? f & 1 : f & 2) ? x : h.i16());
      t.hmtx = i16s([...advance.flatMap((a, i) => [a, side[i]]), ...side.slice(wide)]);
    }
  }
  const tags = Object.keys(t).filter(q => !DROP.has(q)).sort();
  const head = Buffer.alloc(12 + 16 * tags.length), log = Math.floor(Math.log2(tags.length));
  head.writeUInt32BE(flavor, 0);
  [tags.length, 16 << log, log, 16 * tags.length - (16 << log)].forEach((v, i) => head.writeUInt16BE(v, 4 + 2 * i));
  let at = head.length;
  const bodies = tags.map((tag, i) => {
    const pad = Buffer.concat([t[tag], Buffer.alloc((4 - t[tag].length % 4) % 4)]);
    let sum = 0;
    for (let k = 0; k < pad.length; k += 4) sum = (sum + pad.readUInt32BE(k)) >>> 0;
    head.write(tag, 12 + 16 * i, 'latin1');
    [sum, at, t[tag].length].forEach((v, k) => head.writeUInt32BE(v, 16 + 16 * i + 4 * k));
    at += pad.length;
    return pad;
  });
  return {file: Buffer.concat([head, ...bodies]), name: t.name};
}

/// Entry `id` of the name table.
function nameOf(b, id) {
  for (let i = 0; i < b.readUInt16BE(2); i++) {
    const at = 6 + 12 * i, [platform, , , which, length, offset] = [0, 2, 4, 6, 8, 10].map(k => b.readUInt16BE(at + k));
    if (which !== id) continue;
    const from = b.readUInt16BE(4) + offset, raw = Buffer.from(b.subarray(from, from + length));
    return platform === 1 ? raw.toString('latin1') : raw.swap16().toString('utf16le');
  }
}

mkdirSync(root + 'assets/fonts', {recursive: true});
const real = {}, notes = {};
let size = 0;
for (const [family, styles] of Object.entries(faces)) {
  for (const file of Object.values(styles)) {
    const {file: ttf, name} = toTtf(files[file]);
    const to = file.replace('.woff2', '.ttf');
    writeFileSync(root + 'assets/fonts/' + to, ttf);
    size += ttf.length;
    real[family] ??= nameOf(name, 16) ?? nameOf(name, 1);
    notes[real[family]] ??= [nameOf(name, 0), nameOf(name, 13)].filter(Boolean).join('\n  ');
  }
}
const ofl = readFileSync(root + 'clipart/ICONS-LICENSE.txt', 'utf8').match(/PREAMBLE\n.*?OTHER DEALINGS IN THE FONT SOFTWARE\./s);
writeFileSync(root + 'assets/fonts/LICENSES.txt', 'The fonts in this folder and their licenses, as written in the files. Hinting was removed.\n\n' +
  Object.entries(notes).map(([k, v]) => `${k}\n  ${v}\n`).join('\n') + '\n\nSIL OPEN FONT LICENSE Version 1.1 - 26 February 2007\n\n' + ofl[0] + '\n');

// ---------------------------------------------------------------- templates and artwork

let heading = '';
const templates = [];
for (const q of library) {
  if (q.heading) { heading = q.heading; continue; }
  const layers = q.layers.map(l => {
    if (l.type === 'icon') return {icon: l.icon, x: l.x, y: l.y, size: l.size, angle: l.angle};
    const {font, bold, italic} = l.runs[0];
    if (l.runs.some(r => r.font !== font || r.bold !== bold || r.italic !== italic || r.scale !== 1) || l.case) throw Error('Mixed text styles in ' + q.id);
    return {text: l.runs.map((r, i) => (i && r.break ? '\n' : '') + r.text).join(''), font: real[font], bold, italic, x: l.x, y: l.y, size: l.size, angle: l.angle, align: l.align, spacing: l.spacing ?? 0, leading: l.leading ?? 1.26, arc: l.arc ?? 0};
  });
  templates.push({pane: q.pane, heading, id: q.id, name: q.name, layers});
}
writeFileSync(root + 'clipart/designer.json', '[\n' + templates.map(t => JSON.stringify(t)).join(',\n') + '\n]\n');

const rows = Object.entries(icons).map(([id, q]) => {
  if (q.paths.length !== 1 || q.units !== 100) throw Error('Unexpected drawing: ' + id);
  const row = ['studio/' + id, q.name, q.category, id.replaceAll('-', ' ') + ' ' + q.name.toLowerCase(), 100, 100, q.paths[0][0], q.paths[0][1]];
  if (row.some(c => /[\t\n"]/.test(c))) throw Error('Unexpected text: ' + id);
  return row.join('\t');
});
writeFileSync(root + 'clipart/designer.tsv', rows.join('\n'));
console.log(`${templates.length} templates, ${rows.length} drawings, ${Object.values(faces).flatMap(Object.values).length} fonts (${Math.round(size / 1000)} kB):`, real);
