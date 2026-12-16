// PNG export of a figure: its title over its picture, an SVG drawing (styles inlined, as an
// image has no stylesheet) or a canvas, at twice the screen's size, on the theme's surface.
import type { Line } from "./charts";
import { saveBlob } from "./storage";

const SCALE = 2;
const PAD = 12;
const TITLE = 22;
/** The computed styles an SVG drawing needs once it is an image without the page's CSS. */
const STYLES = [
  "fill", "fill-opacity", "stroke", "stroke-width", "stroke-opacity", "stroke-dasharray", "stroke-linecap",
  "stroke-linejoin", "opacity", "font-family", "font-size", "font-weight", "text-anchor", "dominant-baseline",
  "visibility", "display", "vector-effect",
];

const css = (name: string): string => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

/** Returns `svg` drawn as an image of its size on screen: a copy with every style inlined. */
async function svgImage(svg: SVGSVGElement): Promise<{ image: HTMLImageElement; width: number; height: number }> {
  const { width, height } = svg.getBoundingClientRect();
  const copy = svg.cloneNode(true) as SVGSVGElement;
  const from = [svg, ...svg.querySelectorAll("*")];
  const to = [copy, ...copy.querySelectorAll("*")];
  from.forEach((el, i) => {
    const style = getComputedStyle(el);
    (to[i] as SVGElement).setAttribute("style", STYLES.map((p) => `${p}:${style.getPropertyValue(p)}`).join(";"));
  });
  copy.setAttribute("xmlns", "http://www.w3.org/2000/svg");
  copy.setAttribute("width", String(width));
  copy.setAttribute("height", String(height));
  copy.querySelectorAll("title").forEach((t) => t.remove());
  const url = URL.createObjectURL(new Blob([new XMLSerializer().serializeToString(copy)], { type: "image/svg+xml" }));
  try {
    const image = new Image();
    image.src = url;
    await image.decode();
    return { image, width, height };
  } finally {
    URL.revokeObjectURL(url);
  }
}

/**
 * Returns a PNG of `title` over `picture` (an SVG drawing or a canvas, drawn at its size on
 * screen), with `lines`' legend under it when given.
 */
export async function figurePng(title: string, picture: SVGSVGElement | HTMLCanvasElement, lines: Line[] = []): Promise<Blob> {
  const art =
    picture instanceof HTMLCanvasElement
      ? { image: picture, width: picture.clientWidth, height: picture.clientHeight }
      : await svgImage(picture);
  const font = css("--font");
  const legend = lines.length ? 20 : 0;
  const canvas = document.createElement("canvas");
  canvas.width = (art.width + 2 * PAD) * SCALE;
  canvas.height = (art.height + 2 * PAD + TITLE + legend) * SCALE;
  const ctx = canvas.getContext("2d")!;
  ctx.scale(SCALE, SCALE);
  ctx.fillStyle = css("--surface");
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.fillStyle = css("--ink");
  ctx.font = `600 13px ${font}`;
  ctx.textBaseline = "middle";
  ctx.fillText(title, PAD, PAD + TITLE / 2 - 3);
  ctx.drawImage(art.image, PAD, PAD + TITLE, art.width, art.height);
  let x = PAD;
  const y = PAD + TITLE + art.height + legend / 2;
  ctx.font = `11px ${font}`;
  for (const l of lines) {
    ctx.strokeStyle = l.color;
    ctx.lineWidth = 2;
    ctx.setLineDash(l.dash ?? []);
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.lineTo(x + 16, y);
    ctx.stroke();
    ctx.fillStyle = css("--ink-2");
    ctx.fillText(l.label, x + 20, y);
    x += 20 + ctx.measureText(l.label).width + 14;
  }
  return new Promise((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("no PNG"))), "image/png"));
}

/** Returns `title` as a file name: drevezak-spl-at-1-m.png. */
export const pngName = (title: string): string =>
  `drevezak-${title.toLowerCase().replace(/\(.*?\)|:.*$/g, "").trim().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "")}.png`;

/** Saves a PNG of `title` over `picture` (see `figurePng`), asking where in the desktop app. */
export async function savePng(title: string, picture: SVGSVGElement | HTMLCanvasElement, lines: Line[] = []): Promise<void> {
  await saveBlob(await figurePng(title, picture, lines), pngName(title), { name: "PNG image", extensions: ["png"] });
}
