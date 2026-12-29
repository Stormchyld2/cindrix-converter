/**
 * Preview scaling. The page is rendered at exactly the size it is shown in device pixels (CSS size x devicePixelRatio) and
 * displayed 1:1, so the browser never has to resample the raster. (Previously the "Fit" view rendered at 72 dpi and let the
 * browser stretch or shrink it to the pane, which blurred it compared with a browser PDF viewer.)
 */
export interface PreviewScale {
  /** CSS pixels per inch the page is displayed at. */
  cssDpi: number;
  /** Resolution to render at so the bitmap has exactly the device pixels the page occupies. */
  renderDpi: number;
  /** Displayed width of the page in CSS pixels. */
  cssWidth: number;
}

export const MIN_DPI = 24;
export const MAX_RENDER_DPI = 400;

/** `zoom` is relative to fit-page (1 = the whole page fits the box). */
export function previewScale(pageWpt: number, pageHpt: number, boxW: number, boxH: number, zoom: number, dpr: number, pad = 16): PreviewScale {
  const d = Number.isFinite(dpr) && dpr > 0 ? dpr : 1;
  const w = Math.max(pageWpt, 1), h = Math.max(pageHpt, 1);
  const fit = Math.min(Math.max(boxW - pad, 50) / w, Math.max(boxH - pad, 50) / h) * 72; // css dpi at fit-page
  const cssDpi = Math.max(MIN_DPI / d, fit * zoom);
  // make the bitmap an integral number of device pixels wide, then derive the exact dpi from that
  const devW = Math.max(1, Math.round((w / 72) * cssDpi * d));
  const renderDpi = Math.min(MAX_RENDER_DPI, Math.max(MIN_DPI, (devW / w) * 72));
  return { cssDpi, renderDpi, cssWidth: devW / d };
}
