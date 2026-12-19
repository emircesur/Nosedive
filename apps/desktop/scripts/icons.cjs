const fs = require("node:fs");
const path = require("node:path");
const { Resvg } = require("@resvg/resvg-js");
const src = fs.readFileSync(path.join(__dirname, "../src/mark.svg"));
const dest = path.join(__dirname, "../src-tauri/icons");
fs.mkdirSync(dest, { recursive: true });
const sizes = [16, 24, 32, 48, 64, 128, 256];
const render = (width) =>
  new Resvg(src, { fitTo: { mode: "width", value: width } }).render().asPng();
fs.writeFileSync(path.join(dest, "icon.png"), render(512));
fs.writeFileSync(path.join(dest, "mark48.png"), render(48));
const header = Buffer.alloc(6 + 16 * sizes.length);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(sizes.length, 4);
let offset = header.length;
const images = sizes.map((size, i) => {
  const body = render(size);
  const at = 6 + 16 * i;
  header[at] = header[at + 1] = size % 256;
  header.writeUInt16LE(1, at + 4);
  header.writeUInt16LE(32, at + 6);
  header.writeUInt32LE(body.length, at + 8);
  header.writeUInt32LE(offset, at + 12);
  offset += body.length;
  return body;
});
fs.writeFileSync(
  path.join(dest, "icon.ico"),
  Buffer.concat([header, ...images]),
);
