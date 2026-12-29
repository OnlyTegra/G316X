(function () {
  "use strict";

  var appState = null;
  var appLayout = null;
  var activeTab = "dashboard";
  var lastNoticeId = null;
  var toastTimer = null;
  var initialized = false;
  var pendingLanguage = null;
  var pendingLanguageAt = 0;
  var LANG_PENDING_MS = 600;
  var LANG_STORAGE_KEY = "g316x_lang";

  var brightnessDragging = false;
  var brightnessLocalAt = 0;
  var brightnessTimer = null;
  var brightnessPending = null;

  var latestKeys = new Uint32Array(97);
  var latestBar = new Uint32Array(30);
  latestKeys.fill(0xffffffff);
  latestBar.fill(0xffffffff);
  var lastFrameMeta = null;

  var SVG_NS = "http://www.w3.org/2000/svg";

  var DYNAMIC_MODES = {
    rainbow: true,
    rainbowFull: true,
    starlight: true,
    reactiveRipple: true,
    breathing: true,
    aurora: true,
    heatmap: true,
    scanner: true,
  };

  function isDynamicMode(mode) {
    return Boolean(mode && typeof mode === "object" && DYNAMIC_MODES[mode.type]);
  }

  function i18n() {
    return window.G316X_I18N || null;
  }

  function t(key, params) {
    var mod = i18n();
    if (mod && typeof mod.t === "function") return mod.t(key, params);
    return key;
  }

  function getLanguage() {
    var mod = i18n();
    return mod && typeof mod.getLanguage === "function" ? mod.getLanguage() : "en";
  }

  function normalizeLanguage(code) {
    var mod = i18n();
    return mod && typeof mod.normalizeLang === "function" ? mod.normalizeLang(code) : "en";
  }

  function syncLangSelect(code) {
    var sel = document.getElementById("lang-select");
    if (sel && sel.value !== code) sel.value = code;
  }

  function saveStoredLanguage(code) {
    try {
      if (window.localStorage) window.localStorage.setItem(LANG_STORAGE_KEY, code);
    } catch (_) {}
  }

  function readStoredLanguage() {
    try {
      if (window.localStorage) return window.localStorage.getItem(LANG_STORAGE_KEY);
    } catch (_) {}
    return null;
  }

  function setLanguage(code, notifyBackend) {
    var mod = i18n();
    var normalized = normalizeLanguage(code);
    if (notifyBackend) {
      pendingLanguage = normalized;
      pendingLanguageAt = Date.now();
    }
    if (mod && typeof mod.setLanguage === "function") mod.setLanguage(normalized);
    syncLangSelect(normalized);
    saveStoredLanguage(normalized);
    if (notifyBackend) sendIpc({ type: "setLanguage", language: normalized });
    updateChromeStatus(appState, lastFrameMeta);
    renderActiveTab();
  }

  function clampByte(v) {
    var n = Math.round(Number(v) || 0);
    return n < 0 ? 0 : n > 255 ? 255 : n;
  }

  function toHex2(v) {
    return clampByte(v).toString(16).padStart(2, "0").toUpperCase();
  }

  function rgbToHex(r, g, b) {
    return "#" + toHex2(r) + toHex2(g) + toHex2(b);
  }

  function hexToRgb(hex) {
    if (typeof hex !== "string") return null;
    var s = hex.trim().replace(/^#/, "");
    if (/^[0-9a-fA-F]{3}$/.test(s)) {
      s = s[0] + s[0] + s[1] + s[1] + s[2] + s[2];
    }
    if (!/^[0-9a-fA-F]{6}$/.test(s)) return null;
    return {
      r: parseInt(s.slice(0, 2), 16),
      g: parseInt(s.slice(2, 4), 16),
      b: parseInt(s.slice(4, 6), 16),
    };
  }

  function normalizeRgbArray(c, fallback) {
    var fb = Array.isArray(fallback) ? fallback : [0, 0, 0];
    if (Array.isArray(c) && c.length >= 3) {
      return [clampByte(c[0]), clampByte(c[1]), clampByte(c[2])];
    }
    if (c && typeof c === "object" && ("r" in c || "g" in c || "b" in c)) {
      return [clampByte(c.r), clampByte(c.g), clampByte(c.b)];
    }
    return [clampByte(fb[0]), clampByte(fb[1]), clampByte(fb[2])];
  }

  function packRgb(r, g, b) {
    return ((clampByte(r) << 16) | (clampByte(g) << 8) | clampByte(b)) >>> 0;
  }

  function unpackRgb(packed) {
    var p = packed >>> 0;
    return [(p >>> 16) & 255, (p >>> 8) & 255, p & 255];
  }

  function rgbToHsv(r, g, b) {
    var rn = clampByte(r) / 255;
    var gn = clampByte(g) / 255;
    var bn = clampByte(b) / 255;
    var max = Math.max(rn, gn, bn);
    var min = Math.min(rn, gn, bn);
    var d = max - min;
    var h = 0;
    var s = max === 0 ? 0 : d / max;
    var v = max;
    if (d !== 0) {
      if (max === rn) h = ((gn - bn) / d + (gn < bn ? 6 : 0)) / 6;
      else if (max === gn) h = ((bn - rn) / d + 2) / 6;
      else h = ((rn - gn) / d + 4) / 6;
    }
    return { h: h * 360, s: s, v: v };
  }

  function hsvToRgb(h, s, v) {
    var hh = (((h % 360) + 360) % 360) / 60;
    var ss = Math.max(0, Math.min(1, s));
    var vv = Math.max(0, Math.min(1, v));
    var c = vv * ss;
    var x = c * (1 - Math.abs((hh % 2) - 1));
    var m = vv - c;
    var r = 0, g = 0, b = 0;
    if (hh < 1) { r = c; g = x; }
    else if (hh < 2) { r = x; g = c; }
    else if (hh < 3) { g = c; b = x; }
    else if (hh < 4) { g = x; b = c; }
    else if (hh < 5) { r = x; b = c; }
    else { r = c; b = x; }
    return {
      r: Math.round((r + m) * 255),
      g: Math.round((g + m) * 255),
      b: Math.round((b + m) * 255),
    };
  }

  function createSvgIcon(paths, size, strokeWidth) {
    var s = size || 14;
    var svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("viewBox", "0 0 16 16");
    svg.setAttribute("width", String(s));
    svg.setAttribute("height", String(s));
    svg.setAttribute("fill", "none");
    svg.setAttribute("stroke", "currentColor");
    svg.setAttribute("stroke-width", String(strokeWidth || 1.75));
    svg.setAttribute("stroke-linecap", "round");
    svg.setAttribute("stroke-linejoin", "round");
    svg.setAttribute("aria-hidden", "true");
    svg.setAttribute("class", s >= 16 ? "icon icon-md" : "icon icon-sm");

    for (var i = 0; i < paths.length; i++) {
      var def = paths[i];
      var node = document.createElementNS(SVG_NS, def.tag || "path");
      var keys = Object.keys(def);
      for (var j = 0; j < keys.length; j++) {
        var k = keys[j];
        if (k !== "tag") node.setAttribute(k, String(def[k]));
      }
      svg.appendChild(node);
    }
    return svg;
  }

  function syncSliderFill(inputEl) {
    if (!inputEl) return;
    var min = Number(inputEl.min);
    var max = Number(inputEl.max);
    var val = Number(inputEl.value);
    if (!Number.isFinite(min)) min = 0;
    if (!Number.isFinite(max)) max = 100;
    if (!Number.isFinite(val)) val = min;
    var pct = max > min ? ((val - min) / (max - min)) * 100 : 0;
    pct = Math.max(0, Math.min(100, pct));
    inputEl.style.setProperty("--slider-pct", pct.toFixed(2) + "%");
  }

  // Reusable zero-dependency Canvas HSV Picker widget
  function createHsvPicker(initialRgb, onChange) {
    var root = document.createElement("div");
    root.className = "hsv-picker";

    var svWrap = document.createElement("div");
    svWrap.className = "hsv-sv-wrap";
    var svCanvas = document.createElement("canvas");
    svCanvas.className = "hsv-sv-canvas";
    svCanvas.width = 240;
    svCanvas.height = 136;
    var svThumb = document.createElement("span");
    svThumb.className = "hsv-sv-thumb";
    svWrap.appendChild(svCanvas);
    svWrap.appendChild(svThumb);

    var hueWrap = document.createElement("div");
    hueWrap.className = "hsv-hue-wrap";
    var hueCanvas = document.createElement("canvas");
    hueCanvas.className = "hsv-hue-canvas";
    hueCanvas.width = 240;
    hueCanvas.height = 12;
    var hueThumb = document.createElement("span");
    hueThumb.className = "hsv-hue-thumb";
    hueWrap.appendChild(hueCanvas);
    hueWrap.appendChild(hueThumb);

    root.appendChild(svWrap);
    root.appendChild(hueWrap);

    var init = normalizeRgbArray(initialRgb, [0, 180, 230]);
    var hsv = rgbToHsv(init[0], init[1], init[2]);
    var svCtx = svCanvas.getContext("2d");
    var hueCtx = hueCanvas.getContext("2d");

    function drawHue() {
      var w = hueCanvas.width;
      var h = hueCanvas.height;
      var grad = hueCtx.createLinearGradient(0, 0, w, 0);
      grad.addColorStop(0.0, "#ff0000");
      grad.addColorStop(0.167, "#ffff00");
      grad.addColorStop(0.333, "#00ff00");
      grad.addColorStop(0.5, "#00ffff");
      grad.addColorStop(0.667, "#0000ff");
      grad.addColorStop(0.833, "#ff00ff");
      grad.addColorStop(1.0, "#ff0000");
      hueCtx.fillStyle = grad;
      hueCtx.fillRect(0, 0, w, h);
    }

    function drawSv() {
      var w = svCanvas.width;
      var h = svCanvas.height;
      var hueRgb = hsvToRgb(hsv.h, 1, 1);
      svCtx.fillStyle = rgbToHex(hueRgb.r, hueRgb.g, hueRgb.b);
      svCtx.fillRect(0, 0, w, h);

      var whiteGrad = svCtx.createLinearGradient(0, 0, w, 0);
      whiteGrad.addColorStop(0, "rgba(255,255,255,1)");
      whiteGrad.addColorStop(1, "rgba(255,255,255,0)");
      svCtx.fillStyle = whiteGrad;
      svCtx.fillRect(0, 0, w, h);

      var blackGrad = svCtx.createLinearGradient(0, 0, 0, h);
      blackGrad.addColorStop(0, "rgba(0,0,0,0)");
      blackGrad.addColorStop(1, "rgba(0,0,0,1)");
      svCtx.fillStyle = blackGrad;
      svCtx.fillRect(0, 0, w, h);
    }

    function positionThumbs() {
      svThumb.style.left = (hsv.s * 100).toFixed(2) + "%";
      svThumb.style.top = ((1 - hsv.v) * 100).toFixed(2) + "%";
      var cur = hsvToRgb(hsv.h, hsv.s, hsv.v);
      svThumb.style.backgroundColor = rgbToHex(cur.r, cur.g, cur.b);

      hueThumb.style.left = ((hsv.h / 360) * 100).toFixed(2) + "%";
      var pure = hsvToRgb(hsv.h, 1, 1);
      hueThumb.style.backgroundColor = rgbToHex(pure.r, pure.g, pure.b);
    }

    function setFromRgb(rgb, preserveHue) {
      var arr = normalizeRgbArray(rgb, [0, 0, 0]);
      var next = rgbToHsv(arr[0], arr[1], arr[2]);
      if (preserveHue && next.s < 0.001) {
        next.h = hsv.h;
      }
      hsv = next;
      drawSv();
      positionThumbs();
    }

    function bindDrag(el, onUpdate) {
      var dragging = false;
      function handle(ev, immediate) {
        var r = el.getBoundingClientRect();
        if (r.width <= 0 || r.height <= 0) return;
        var nx = Math.max(0, Math.min(1, (ev.clientX - r.left) / r.width));
        var ny = Math.max(0, Math.min(1, (ev.clientY - r.top) / r.height));
        onUpdate(nx, ny, immediate);
      }
      el.addEventListener("pointerdown", function (ev) {
        ev.preventDefault();
        dragging = true;
        if (el.setPointerCapture) el.setPointerCapture(ev.pointerId);
        handle(ev, false);
      });
      el.addEventListener("pointermove", function (ev) {
        if (!dragging) return;
        handle(ev, false);
      });
      el.addEventListener("pointerup", function (ev) {
        if (!dragging) return;
        dragging = false;
        handle(ev, true);
      });
      el.addEventListener("pointercancel", function () {
        dragging = false;
      });
    }

    bindDrag(svWrap, function (nx, ny, immediate) {
      hsv.s = nx;
      hsv.v = 1 - ny;
      positionThumbs();
      var rgb = hsvToRgb(hsv.h, hsv.s, hsv.v);
      if (onChange) onChange(rgb, immediate);
    });

    bindDrag(hueWrap, function (nx, _ny, immediate) {
      hsv.h = nx * 360;
      drawSv();
      positionThumbs();
      var rgb = hsvToRgb(hsv.h, hsv.s, hsv.v);
      if (onChange) onChange(rgb, immediate);
    });

    drawHue();
    drawSv();
    positionThumbs();

    return {
      root: root,
      setFromRgb: setFromRgb,
      getRgb: function () {
        return hsvToRgb(hsv.h, hsv.s, hsv.v);
      },
    };
  }

  // Shared floating HSV popover for compact color swatches
  var activePopover = null;
  var activePopoverAnchor = null;

  function closeColorPopover() {
    if (activePopover && activePopover.parentNode) {
      activePopover.parentNode.removeChild(activePopover);
    }
    activePopover = null;
    activePopoverAnchor = null;
  }

  function openColorPopover(anchorEl, initialRgb, onPick) {
    if (activePopoverAnchor === anchorEl) {
      closeColorPopover();
      return;
    }
    closeColorPopover();

    var pop = document.createElement("div");
    pop.className = "color-popover";
    pop.setAttribute("role", "dialog");

    var hexRow = document.createElement("div");
    hexRow.className = "color-popover-hexrow";
    var hexInput = document.createElement("input");
    hexInput.type = "text";
    hexInput.className = "text-input mono";
    hexInput.maxLength = 7;
    var initArr = normalizeRgbArray(initialRgb, [0, 180, 230]);
    hexInput.value = rgbToHex(initArr[0], initArr[1], initArr[2]);
    hexRow.appendChild(hexInput);

    var picker = createHsvPicker(initArr, function (rgb, immediate) {
      hexInput.value = rgbToHex(rgb.r, rgb.g, rgb.b);
      if (onPick) onPick([rgb.r, rgb.g, rgb.b], immediate);
    });

    hexInput.addEventListener("input", function () {
      var v = hexInput.value.trim();
      var rgb = hexToRgb(v.startsWith("#") ? v : "#" + v);
      if (rgb) {
        picker.setFromRgb([rgb.r, rgb.g, rgb.b], false);
        if (onPick) onPick([rgb.r, rgb.g, rgb.b], false);
      }
    });
    hexInput.addEventListener("keydown", function (ev) {
      if (ev.key === "Enter" || ev.key === "Escape") {
        closeColorPopover();
      }
    });

    pop.appendChild(picker.root);
    pop.appendChild(hexRow);
    document.body.appendChild(pop);

    var rect = anchorEl.getBoundingClientRect();
    var popW = 244;
    var popH = 210;
    var left = Math.min(window.innerWidth - popW - 10, Math.max(10, rect.right - popW));
    var top = rect.bottom + 6;
    if (top + popH > window.innerHeight - 34) {
      top = Math.max(48, rect.top - popH - 6);
    }
    pop.style.left = left + "px";
    pop.style.top = top + "px";

    activePopover = pop;
    activePopoverAnchor = anchorEl;
  }

  document.addEventListener("pointerdown", function (ev) {
    if (!activePopover) return;
    if (activePopover.contains(ev.target)) return;
    if (activePopoverAnchor && activePopoverAnchor.contains(ev.target)) return;
    closeColorPopover();
  });

  function sendIpc(cmd) {
    try {
      if (window.ipc && typeof window.ipc.postMessage === "function") {
        window.ipc.postMessage(JSON.stringify(cmd));
      }
    } catch (err) {
      console.error("[G316X] IPC postMessage error:", err);
    }
  }

  function getState() { return appState; }
  function getLayout() { return appLayout; }
  function getActiveTab() { return activeTab; }

  function renderActiveTab() {
    if (!appState) return;
    var api = window.G316X || {};
    if (activeTab === "dashboard" && typeof api.renderDashboard === "function") {
      api.renderDashboard(appState, appLayout);
      if (typeof api.applyDashboardFrame === "function" && lastFrameMeta) {
        api.applyDashboardFrame(lastFrameMeta);
      }
    } else if (activeTab === "lights" && typeof api.renderLights === "function") {
      api.renderLights(appState, appLayout);
      if (typeof api.applyLightsFrame === "function" && lastFrameMeta) {
        api.applyLightsFrame(lastFrameMeta);
      }
    } else if (activeTab === "settings" && typeof api.renderSettings === "function") {
      api.renderSettings(appState);
    }
  }

  function switchTab(tabId, emitIpc) {
    if (!tabId) return;
    closeColorPopover();
    activeTab = tabId;

    var tabButtons = document.querySelectorAll(".nav-tab[data-tab]");
    tabButtons.forEach(function (btn) {
      var isActive = btn.getAttribute("data-tab") === tabId;
      btn.classList.toggle("active", isActive);
      btn.setAttribute("aria-selected", isActive ? "true" : "false");
      btn.setAttribute("tabindex", isActive ? "0" : "-1");
    });

    var panes = document.querySelectorAll(".tab-pane");
    panes.forEach(function (pane) {
      pane.classList.toggle("active", pane.id === "tab-" + tabId);
    });

    if (emitIpc !== false) {
      sendIpc({ type: "setActiveTab", tab: tabId });
    }
    renderActiveTab();
  }

  function updateChromeStatus(state, frameMeta) {
    var conn = (state && state.connection) || {};
    var dot = document.getElementById("sb-conn-dot");
    var text = document.getElementById("sb-conn-text");
    var badge = document.getElementById("sb-backend-badge");
    var fpsEl = document.getElementById("sb-fps");
    var afkEl = document.getElementById("sb-afk");

    if (dot && text) {
      var connected = conn.connected === true;
      var hasError = typeof conn.lastError === "string" && conn.lastError.trim().length > 0 && !connected;
      dot.className = "status-dot " + (connected ? "status-dot-ok" : hasError ? "status-dot-err" : "status-dot-warn");
      text.textContent = connected
        ? t("status.connected")
        : hasError
          ? t("status.disconnected")
          : state
            ? t("status.searching")
            : t("status.waiting");
    }

    if (badge) {
      var mode = conn.backendMode === "lamp_array"
        ? "lamp_array"
        : conn.backendMode === "hid"
          ? "hid"
          : "sdk";
      badge.textContent = mode === "lamp_array"
        ? t("status.backendLampArray")
        : mode === "hid"
          ? t("status.backendHid")
          : t("status.backendSdk");
      badge.classList.toggle("hw-badge-lamp", mode === "lamp_array");
      badge.classList.toggle("hw-badge-hid", mode === "hid");
    }

    if (fpsEl) {
      var fpsVal = frameMeta && typeof frameMeta.fps === "number"
        ? frameMeta.fps
        : typeof conn.actualFps === "number"
          ? conn.actualFps
          : null;
      fpsEl.textContent = fpsVal !== null && fpsVal > 0
        ? t("status.fps", { fps: Math.round(fpsVal) })
        : "— FPS";
    }

    if (afkEl) {
      var isAfk = frameMeta && typeof frameMeta.isAfk === "boolean"
        ? frameMeta.isAfk
        : Boolean(conn.isAfk);
      afkEl.textContent = isAfk ? t("status.afk") : t("status.active");
      afkEl.classList.toggle("is-afk", isAfk);
    }

    // Sync topbar global brightness slider if not actively dragging
    var bSlider = document.getElementById("global-brightness");
    var bVal = document.getElementById("global-brightness-val");
    if (bSlider && state && state.effectParams && !brightnessDragging && Date.now() - brightnessLocalAt > 400) {
      var br = Number(state.effectParams.brightness);
      if (Number.isFinite(br)) {
        br = Math.max(5, Math.min(100, Math.round(br)));
        if (bSlider.value !== String(br)) {
          bSlider.value = String(br);
          syncSliderFill(bSlider);
        }
        if (bVal) bVal.textContent = br + "%";
      }
    }
  }

  function hideToast() {
    var banner = document.getElementById("toast-banner");
    if (banner) banner.classList.add("hidden");
    if (toastTimer) { clearTimeout(toastTimer); toastTimer = null; }
  }

  function showToast(notice) {
    var banner = document.getElementById("toast-banner");
    var textEl = document.getElementById("toast-text");
    var iconHost = document.getElementById("toast-icon");
    if (!banner || !textEl) return;

    var message = notice.text || notice.message || "";
    if (!message) return;
    var isError = notice.isError === true;

    banner.classList.remove("toast-ok", "toast-err", "hidden");
    banner.classList.add(isError ? "toast-err" : "toast-ok");

    if (iconHost) {
      iconHost.textContent = "";
      iconHost.appendChild(
        createSvgIcon(
          isError
            ? [
                { tag: "path", d: "M8 2 1.8 13h12.4L8 2z" },
                { tag: "path", d: "M8 6.2v3.2" },
                { tag: "circle", cx: 8, cy: 11.2, r: 0.5, fill: "currentColor", stroke: "none" },
              ]
            : [
                { tag: "circle", cx: 8, cy: 8, r: 6 },
                { tag: "path", d: "m5.5 8.1 1.7 1.7 3.3-3.5" },
              ],
          14,
          1.75
        )
      );
    }

    textEl.textContent = message;
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(hideToast, 4000);
  }

  function handleNotice(state) {
    var notice = state && state.notice;
    if (!notice || notice.id === undefined || notice.id === null) return;
    if (notice.id === lastNoticeId) return;
    lastNoticeId = notice.id;
    showToast(notice);
  }

  function installDialogLightDismissFallback() {
    if (typeof HTMLDialogElement === "undefined" || "closedBy" in HTMLDialogElement.prototype) return;
    var outside = function (e, dialog) {
      var r = dialog.getBoundingClientRect();
      return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
    };
    document.querySelectorAll('dialog[closedby="any"]').forEach(function (dialog) {
      var pressedOutside = false;
      dialog.addEventListener("pointerdown", function (e) { pressedOutside = outside(e, dialog); });
      dialog.addEventListener("pointerup", function (e) {
        if (pressedOutside && outside(e, dialog)) dialog.close();
        pressedOutside = false;
      });
    });
  }

  function isTextEditingTarget(target) {
    if (!target) return false;
    var tag = target.tagName;
    return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable;
  }

  function isAnyModalOpen() {
    return Boolean(document.querySelector("dialog[open]"));
  }

  function sendBrightness(val, immediate) {
    var clamped = Math.max(5, Math.min(100, Math.round(Number(val) || 100)));
    brightnessLocalAt = Date.now();
    if (immediate) {
      if (brightnessTimer) { clearTimeout(brightnessTimer); brightnessTimer = null; }
      brightnessPending = null;
      sendIpc({ type: "setEffectParams", params: { brightness: clamped } });
    } else {
      brightnessPending = clamped;
      if (!brightnessTimer) {
        brightnessTimer = setTimeout(function () {
          brightnessTimer = null;
          if (brightnessPending !== null) {
            var p = brightnessPending;
            brightnessPending = null;
            sendIpc({ type: "setEffectParams", params: { brightness: p } });
          }
        }, 40);
      }
    }
  }

  window.G316X = Object.assign(window.G316X || {}, {
    sendIpc: sendIpc,
    switchTab: switchTab,
    getState: getState,
    getLayout: getLayout,
    getActiveTab: getActiveTab,
    rgbToHex: rgbToHex,
    hexToRgb: hexToRgb,
    normalizeRgbArray: normalizeRgbArray,
    packRgb: packRgb,
    unpackRgb: unpackRgb,
    rgbToHsv: rgbToHsv,
    hsvToRgb: hsvToRgb,
    createSvgIcon: createSvgIcon,
    syncSliderFill: syncSliderFill,
    createHsvPicker: createHsvPicker,
    openColorPopover: openColorPopover,
    closeColorPopover: closeColorPopover,
    isDynamicMode: isDynamicMode,
    t: t,
    getLanguage: getLanguage,
    setLanguage: setLanguage,
  });

  window.__g316xOnLayout = function (layout) {
    appLayout = layout || null;
    if (appState) renderActiveTab();
  };

  window.__g316xOnState = function (state) {
    appState = state || null;
    if (appState && typeof appState.language === "string") {
      var incomingLang = normalizeLanguage(appState.language);
      if (pendingLanguage !== null) {
        if (incomingLang === pendingLanguage || Date.now() - pendingLanguageAt >= LANG_PENDING_MS) {
          pendingLanguage = null;
          pendingLanguageAt = 0;
        }
      }
      if (pendingLanguage === null && incomingLang !== getLanguage()) {
        var mod = i18n();
        if (mod && typeof mod.setLanguage === "function") mod.setLanguage(incomingLang);
        syncLangSelect(incomingLang);
        saveStoredLanguage(incomingLang);
      } else if (pendingLanguage === null) {
        syncLangSelect(incomingLang);
      }
    }

    if (appState && appState.metadata && appState.metadata.version) {
      var modV = i18n();
      if (modV && typeof modV.setVersion === "function") {
        modV.setVersion(String(appState.metadata.version));
      }
    }

    // Fallback: pack state colors if __g316xOnFrame hasn't provided live frames yet
    if (appState && Array.isArray(appState.keyColors) && appState.keyColors.length > 0) {
      for (var i = 0; i < Math.min(97, appState.keyColors.length); i++) {
        var kc = appState.keyColors[i];
        if (Array.isArray(kc) && kc.length >= 3) {
          latestKeys[i] = packRgb(kc[0], kc[1], kc[2]);
        }
      }
    }
    if (appState && Array.isArray(appState.barColors) && appState.barColors.length > 0) {
      for (var j = 0; j < Math.min(30, appState.barColors.length); j++) {
        var bc = appState.barColors[j];
        if (Array.isArray(bc) && bc.length >= 3) {
          latestBar[j] = packRgb(bc[0], bc[1], bc[2]);
        }
      }
    }

    updateChromeStatus(appState, lastFrameMeta);
    handleNotice(appState);
    renderActiveTab();
  };

  window.__g316xOnFrame = function (frame) {
    if (!frame) return;
    if (Array.isArray(frame.keys)) {
      for (var i = 0; i < Math.min(97, frame.keys.length); i++) {
        latestKeys[i] = frame.keys[i] >>> 0;
      }
    }
    if (Array.isArray(frame.bar)) {
      for (var j = 0; j < Math.min(30, frame.bar.length); j++) {
        latestBar[j] = frame.bar[j] >>> 0;
      }
    }
    lastFrameMeta = {
      seq: frame.seq,
      fps: frame.fps,
      framesSent: frame.framesSent,
      isAfk: frame.isAfk,
      keys: latestKeys,
      bar: latestBar,
    };

    // Update slim bottom status bar FPS / AFK
    var fpsEl = document.getElementById("sb-fps");
    if (fpsEl && typeof frame.fps === "number") {
      fpsEl.textContent = frame.fps > 0 ? t("status.fps", { fps: Math.round(frame.fps) }) : "— FPS";
    }
    var afkEl = document.getElementById("sb-afk");
    if (afkEl && typeof frame.isAfk === "boolean") {
      afkEl.textContent = frame.isAfk ? t("status.afk") : t("status.active");
      afkEl.classList.toggle("is-afk", frame.isAfk);
    }

    var api = window.G316X || {};
    if (activeTab === "lights" && typeof api.applyLightsFrame === "function") {
      api.applyLightsFrame(lastFrameMeta);
    } else if (activeTab === "dashboard" && typeof api.applyDashboardFrame === "function") {
      api.applyDashboardFrame(lastFrameMeta);
    }
  };

  document.addEventListener("DOMContentLoaded", function () {
    if (initialized) return;
    initialized = true;

    var initialLang = normalizeLanguage(readStoredLanguage() || "en");
    var mod = i18n();
    if (mod && typeof mod.setLanguage === "function") mod.setLanguage(initialLang, true);
    syncLangSelect(initialLang);

    var langSelect = document.getElementById("lang-select");
    if (langSelect) {
      langSelect.addEventListener("change", function () {
        setLanguage(langSelect.value, true);
      });
    }

    // Global Brightness Slider
    var bSlider = document.getElementById("global-brightness");
    var bVal = document.getElementById("global-brightness-val");
    if (bSlider) {
      syncSliderFill(bSlider);
      bSlider.addEventListener("pointerdown", function () { brightnessDragging = true; });
      bSlider.addEventListener("pointerup", function () { brightnessDragging = false; });
      bSlider.addEventListener("pointercancel", function () { brightnessDragging = false; });
      bSlider.addEventListener("input", function () {
        var v = Number(bSlider.value);
        if (bVal) bVal.textContent = v + "%";
        syncSliderFill(bSlider);
        sendBrightness(v, false);
      });
      bSlider.addEventListener("change", function () {
        brightnessDragging = false;
        var v = Number(bSlider.value);
        if (bVal) bVal.textContent = v + "%";
        syncSliderFill(bSlider);
        sendBrightness(v, true);
      });
    }

    installDialogLightDismissFallback();

    var shortcutsDialog = document.getElementById("dialog-shortcuts");
    var exitDialog = document.getElementById("dialog-exit");

    if (shortcutsDialog) {
      shortcutsDialog.addEventListener("close", function () {
        shortcutsDialog.returnValue = "";
      });
    }

    if (exitDialog) {
      exitDialog.addEventListener("close", function () {
        var action = exitDialog.returnValue;
        exitDialog.returnValue = "";
        if (action === "tray") sendIpc({ type: "minimizeToTray" });
        else if (action === "exit") sendIpc({ type: "exitApp" });
      });
    }

    var dlgTray = document.getElementById("dlg-btn-tray");
    if (dlgTray) {
      dlgTray.addEventListener("click", function () {
        if (shortcutsDialog) shortcutsDialog.close();
        sendIpc({ type: "minimizeToTray" });
      });
    }
    var dlgExit = document.getElementById("dlg-btn-exit");
    if (dlgExit) {
      dlgExit.addEventListener("click", function () {
        if (shortcutsDialog) shortcutsDialog.close();
        if (exitDialog && typeof exitDialog.showModal === "function") exitDialog.showModal();
        else sendIpc({ type: "exitApp" });
      });
    }

    // WAI-ARIA Tablist navigation (roving tabindex + ArrowLeft/ArrowRight/Home/End)
    var tabButtons = Array.prototype.slice.call(document.querySelectorAll(".nav-tab[data-tab]"));
    tabButtons.forEach(function (btn, idx) {
      btn.addEventListener("click", function () {
        switchTab(btn.getAttribute("data-tab"), true);
      });
      btn.addEventListener("keydown", function (ev) {
        var nextIdx = -1;
        if (ev.key === "ArrowRight") nextIdx = (idx + 1) % tabButtons.length;
        else if (ev.key === "ArrowLeft") nextIdx = (idx - 1 + tabButtons.length) % tabButtons.length;
        else if (ev.key === "Home") nextIdx = 0;
        else if (ev.key === "End") nextIdx = tabButtons.length - 1;
        if (nextIdx >= 0) {
          ev.preventDefault();
          var targetBtn = tabButtons[nextIdx];
          targetBtn.focus();
          switchTab(targetBtn.getAttribute("data-tab"), true);
        }
      });
    });

    // Global keyboard shortcuts
    document.addEventListener("keydown", function (ev) {
      if (isTextEditingTarget(ev.target)) return;
      if (ev.key === "?" && !ev.ctrlKey && !ev.altKey && !ev.metaKey) {
        if (shortcutsDialog && typeof shortcutsDialog.showModal === "function" && !isAnyModalOpen()) {
          ev.preventDefault();
          shortcutsDialog.showModal();
        }
        return;
      }
      if (!ev.ctrlKey || ev.altKey || ev.metaKey || ev.shiftKey) return;
      if (ev.key === "1") { ev.preventDefault(); switchTab("dashboard", true); }
      else if (ev.key === "2") { ev.preventDefault(); switchTab("lights", true); }
      else if (ev.key === "3") { ev.preventDefault(); switchTab("settings", true); }
    });

    var btnShortcuts = document.getElementById("btn-shortcuts");
    if (btnShortcuts && shortcutsDialog) {
      btnShortcuts.addEventListener("click", function () {
        if (typeof shortcutsDialog.showModal === "function" && !shortcutsDialog.open) {
          shortcutsDialog.showModal();
        }
      });
    }

    var btnMinimize = document.getElementById("btn-minimize");
    if (btnMinimize) {
      btnMinimize.addEventListener("click", function () {
        sendIpc({ type: "minimizeToTray" });
      });
    }

    var sbSave = document.getElementById("sb-btn-save");
    if (sbSave) sbSave.addEventListener("click", function () { sendIpc({ type: "saveJsonDefault" }); });
    var sbLoad = document.getElementById("sb-btn-load");
    if (sbLoad) sbLoad.addEventListener("click", function () { sendIpc({ type: "loadJsonDefault" }); });

    var toastBanner = document.getElementById("toast-banner");
    if (toastBanner) toastBanner.addEventListener("click", hideToast);

    sendIpc({ type: "ready" });
    sendIpc({ type: "setActiveTab", tab: activeTab });
  });
})();
