/**
 * wobbly.js — cửa sổ rung kiểu Compiz cho các cửa sổ của Anh 7.
 *
 * Cửa sổ Tauri trong suốt, có lề quanh khung giao diện. Khi kéo thanh tiêu đề,
 * JS tự dời cửa sổ thật theo chuột, còn khung giao diện bị kéo lệch/giãn bởi một
 * lò xo có giảm chấn: phần dưới trễ theo phần trên, thả ra thì đung đưa rồi đứng yên.
 *
 * Trên Linux, hiệu ứng cho MỌI cửa sổ do KWin/Compiz/GNOME làm (xem linux.rs);
 * trên Wayland app không tự dời cửa sổ được nên dùng kéo gốc của hệ thống.
 */
const Wobbly = (() => {
  const K = 170;          // độ cứng lò xo
  const C = 11;           // giảm chấn (nhỏ hơn 2*sqrt(K) nên còn đung đưa)
  // Biên độ tối đa tính theo lề trong suốt quanh khung, để khung lệch mà không bị cắt
  let maxSkew = 2.5, maxStretch = 0.03;

  let enabled = true, nativeDrag = false;
  let el = null, handle = null;
  let dragging = false, maximized = false;
  let startScreenX = 0, startScreenY = 0, startWinX = 0, startWinY = 0;
  let wantX = 0, wantY = 0, sentX = null, sentY = null;
  let lastX = 0, lastY = 0, lastT = 0, velX = 0, velY = 0;
  let skew = 0, skewV = 0, stretch = 0, stretchV = 0;
  let raf = null, prevFrame = 0;

  const clamp = (v, a, b) => Math.max(a, Math.min(b, v));

  async function init(opts = {}) {
    el = opts.el || document.getElementById("mainWindow") || document.querySelector(".window");
    handle = opts.handle || document.querySelector(".titlebar");
    if (!el || !handle) return;
    el.style.transformOrigin = "50% 0";
    el.style.willChange = "transform";
    measure();
    window.addEventListener("resize", measure);
    handle.addEventListener("pointerdown", onDown);
    handle.addEventListener("dblclick", async e => {
      if (e.target.closest("button")) return;
      maximized = !!(await IPC.invoke("win_toggle_maximize"));
      document.body.classList.toggle("maximized", maximized);
    });
    try {
      const info = await IPC.invoke("platform_info");
      if (info) { enabled = info.wobbly !== false; nativeDrag = !!info.wayland; }
    } catch (e) {}
    syncToggle();
  }

  function measure() {
    const r = el.getBoundingClientRect();
    const margin = Math.max(0, Math.min(r.left, window.innerHeight - r.bottom) - 2);
    if (r.height < 50) return;
    maxSkew = Math.min(6, Math.atan(margin / r.height) * 180 / Math.PI);
    maxStretch = Math.min(0.05, margin / r.height);
  }

  function setEnabled(v) { enabled = !!v; if (!enabled) reset(); syncToggle(); }
  function syncToggle() { document.getElementById("toggleWobbly")?.classList.toggle("on", enabled); }
  function setMaximized(v) { maximized = !!v; document.body.classList.toggle("maximized", maximized); }

  async function onDown(e) {
    if (e.button !== 0 || e.target.closest("button, input, select, a")) return;
    if (maximized) return;
    if (!dragging && !raf) measure();
    if (nativeDrag) { IPC.invoke("win_drag"); return; }
    const sx = e.screenX, sy = e.screenY, pid = e.pointerId;
    let pos;
    try { pos = await IPC.invoke("win_pos"); } catch (err) { pos = null; }
    if (!pos) { IPC.invoke("win_drag"); return; }
    try { handle.setPointerCapture(pid); } catch (err) {}
    dragging = true;
    startScreenX = sx; startScreenY = sy;
    startWinX = wantX = pos[0]; startWinY = wantY = pos[1];
    sentX = sentY = null;
    lastX = sx; lastY = sy; lastT = performance.now(); velX = velY = 0;
    handle.addEventListener("pointermove", onMove);
    handle.addEventListener("pointerup", onUp);
    handle.addEventListener("pointercancel", onUp);
    start();
  }

  function onMove(e) {
    if (!dragging) return;
    wantX = startWinX + (e.screenX - startScreenX);
    wantY = startWinY + (e.screenY - startScreenY);
    const now = performance.now(), dt = Math.max(1, now - lastT);
    // vận tốc chuột (px/giây), làm mượt
    velX = velX * 0.6 + ((e.screenX - lastX) / dt) * 1000 * 0.4;
    velY = velY * 0.6 + ((e.screenY - lastY) / dt) * 1000 * 0.4;
    lastX = e.screenX; lastY = e.screenY; lastT = now;
  }

  function onUp(e) {
    dragging = false;
    try { handle.releasePointerCapture(e.pointerId); } catch (err) {}
    handle.removeEventListener("pointermove", onMove);
    handle.removeEventListener("pointerup", onUp);
    handle.removeEventListener("pointercancel", onUp);
    velX = velY = 0;
  }

  function start() {
    if (raf) return;
    prevFrame = performance.now();
    raf = requestAnimationFrame(tick);
  }

  function tick(now) {
    const dt = Math.min(0.032, (now - prevFrame) / 1000);
    prevFrame = now;

    if (dragging && (wantX !== sentX || wantY !== sentY)) {
      sentX = wantX; sentY = wantY;
      IPC.invoke("win_move", { x: wantX, y: wantY });
    }
    // chuột đứng yên thì vận tốc tắt dần
    if (now - lastT > 60) { velX *= 0.7; velY *= 0.7; }

    if (enabled) {
      // phần dưới cửa sổ trễ theo hướng kéo
      const targetSkew = dragging ? clamp(-velX * 0.006, -maxSkew, maxSkew) : 0;
      const targetStretch = dragging ? clamp(-velY * 0.00005, -maxStretch, maxStretch) : 0;
      skewV += ((targetSkew - skew) * K - skewV * C) * dt;
      skew += skewV * dt;
      stretchV += ((targetStretch - stretch) * K - stretchV * C) * dt;
      stretch += stretchV * dt;
      el.style.transform = `skewX(${skew.toFixed(3)}deg) scaleY(${(1 + stretch).toFixed(4)})`;
    }

    const still = Math.abs(skew) < 0.02 && Math.abs(skewV) < 0.05 && Math.abs(stretch) < 0.0003 && Math.abs(stretchV) < 0.001;
    if (!dragging && (still || !enabled)) { reset(); raf = null; return; }
    raf = requestAnimationFrame(tick);
  }

  function reset() {
    skew = skewV = stretch = stretchV = 0;
    if (el) el.style.transform = "";
  }

  return { init, setEnabled, setMaximized, isEnabled: () => enabled };
})();
