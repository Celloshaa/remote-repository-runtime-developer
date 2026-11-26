const https = require('node:https');

const [, endpoint, name, type] = process.argv;
const ciphers = [
  'ECDHE-ECDSA-AES256-GCM-SHA384', 'ECDHE-RSA-AES256-GCM-SHA384',
  'ECDHE-ECDSA-AES128-GCM-SHA256', 'ECDHE-RSA-AES128-GCM-SHA256',
  'ECDHE-ECDSA-CHACHA20-POLY1305', 'ECDHE-RSA-CHACHA20-POLY1305',
  'ECDHE-ECDSA-AES256-SHA384', 'ECDHE-RSA-AES256-SHA384',
  'ECDHE-ECDSA-AES128-SHA256', 'ECDHE-RSA-AES128-SHA256',
  'DHE-RSA-AES256-GCM-SHA384', 'DHE-RSA-AES128-GCM-SHA256',
  'DHE-RSA-AES256-SHA256', 'DHE-RSA-AES128-SHA256',
].join(':');

const url = new URL(endpoint);
url.search = new URLSearchParams({ name, type }).toString();
const request = https.get(url, {
  headers: { Accept: 'application/dns-json' },
  agent: false,
  rejectUnauthorized: true,
  minVersion: 'TLSv1.2',
  maxVersion: 'TLSv1.2',
  ciphers,
  ecdhCurve: 'X25519:P-256:X448:P-521:P-384',
}, response => {
  if (response.statusCode !== 200) {
    process.stderr.write(String(response.statusCode));
    process.exitCode = 1;
    response.destroy();
    return;
  }
  response.on('error', () => { process.exitCode = 1; });
  response.pipe(process.stdout);
});
request.on('error', () => { process.exitCode = 1; });
