// A new node opens its editor before the creation command returns.
function canAutoFitAfterCommand(enabled, editing, cmd) {
  if (!enabled || cmd === 'state' || cmd.startsWith('preview_')) return false;
  return !editing || (!!editing.pending && (cmd === 'add_child' || cmd === 'add_sibling'));
}

// View coordinates only. The scene bounds are supplied by Rust.
function fittedView(bounds, view, width, height) {
  const left = 40, top = 80, right = width - 40, bottom = height - 40;
  if (!bounds || right <= left || bottom <= top || !(view.k > 0)) return null;
  const x = view.x + bounds.cx * view.k, y = view.y + bounds.cy * view.k;
  if (x - bounds.w * view.k / 2 >= left && x + bounds.w * view.k / 2 <= right &&
      y - bounds.h * view.k / 2 >= top && y + bounds.h * view.k / 2 <= bottom) return null;
  const k = Math.min(view.k, (right - left) / Math.max(bounds.w, 1),
    (bottom - top) / Math.max(bounds.h, 1));
  // Keep the current position when possible, shifting only as far as needed.
  const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
  return { k, x: clamp(view.x, left - (bounds.cx - bounds.w / 2) * k,
    right - (bounds.cx + bounds.w / 2) * k),
    y: clamp(view.y, top - (bounds.cy - bounds.h / 2) * k,
      bottom - (bounds.cy + bounds.h / 2) * k) };
}
if (typeof module !== 'undefined') module.exports = { fittedView, canAutoFitAfterCommand };
