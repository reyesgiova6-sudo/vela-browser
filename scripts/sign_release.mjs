// Firma la Release de Vela: genera SHA256SUMS.txt (SHA-256 de cada asset) y
// SHA256SUMS.txt.sig (firma Ed25519 del manifiesto, en base64).
// La clave privada llega en la variable de entorno VELA_SIGNING_KEY (PEM PKCS8
// en base64). La clave pública está embebida en src/updater.rs y publicada en
// el README; Vela verifica ambos archivos antes de instalar una actualización.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';

const DIST = 'dist';
const FILES = [
  'Vela-windows-x64.zip',
  'Vela-windows-x64.msi',
  'Vela-windows-x64-local.msi',
  'vela.dll',
  'Vela.exe',
];

const keyB64 = (process.env.VELA_SIGNING_KEY || '').trim();
if (!keyB64) {
  console.error('Falta VELA_SIGNING_KEY');
  process.exit(1);
}
const pem = Buffer.from(keyB64, 'base64').toString('utf8');
const privateKey = crypto.createPrivateKey(pem);

const lines = [];
for (const name of FILES) {
  const file = path.join(DIST, name);
  if (!fs.existsSync(file)) continue;
  const hex = crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex');
  lines.push(`${hex}  ${name}`);
}
if (!lines.length) {
  console.error('No hay archivos que firmar en dist/');
  process.exit(1);
}
const manifest = `${lines.join('\n')}\n`;
const signature = crypto.sign(null, Buffer.from(manifest, 'utf8'), privateKey);
fs.writeFileSync(path.join(DIST, 'SHA256SUMS.txt'), manifest, 'utf8');
fs.writeFileSync(path.join(DIST, 'SHA256SUMS.txt.sig'), `${signature.toString('base64')}\n`, 'utf8');
console.log(manifest);
console.log('Firma Ed25519 escrita en dist/SHA256SUMS.txt.sig');
