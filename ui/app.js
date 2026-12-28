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

  var SVG_NS = "http://www.w3.org/2000/svg";

  function i18n() {
    return window.G316X_I18N || null;
  }

  function t(key, params) {
    var mod = i18n();
    if (mod && typeof mod.t === "function") {
      return mod.t(key, params);
    }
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
    if (sel && sel.value !== code) {
      sel.value = code;
    }
  }

  function saveStoredLanguage(code) {
    try {
      if (window.localStorage) {
        window.localStorage.setItem(LANG_STORAGE_KEY, code);
      }
    } catch (_) {
      // Ignore storage failures in restricted webviews.
    }
  }

  function readStoredLanguage() {
    try {
      if (window.localStorage) {
        return window.localStorage.getItem(LANG_STORAGE_KEY);
      }
    } catch (_) {
      // Ignore storage failures in restricted webviews.
    }
    return null;
  }

  function setLanguage(code, notifyBackend) {
    var mod = i18n();
    var normalized = normalizeLanguage(code);
    if (notifyBackend) {
      pendingLanguage = normalized;
      pendingLanguageAt = Date.now();
    }
    if (mod && typeof mod.setLanguage === "function") {
      mod.setLanguage(normalized);
    }
    syncLangSelect(normalized);
    saveStoredLanguage(normalized);
    if (notifyBackend) {
      sendIpc({ type: "setLanguage", language: normalized });
    }
    updateHeaderPills(appState);
    renderActiveTab();
  }

  function clampByte(v) {
    var n = Math.round(Number(v) || 0);
    if (n < 0) return 0;
    if (n > 255) return 255;
    return n;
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

  function createSvgIcon(paths, size, strokeWidth) {
    var s = size || 15;
    var svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("viewBox", "0 0 16 16");
    svg.setAttribute("width", String(s));
    svg.setAttribute("height", String(s));
    svg.setAttribute("fill", "none");
    svg.setAttribute("stroke", "currentColor");
    svg.setAttribute("stroke-width", String(strokeWidth || 1.7));
    svg.setAttribute("stroke-linecap", "round");
    svg.setAttribute("stroke-linejoin", "round");
    svg.setAttribute("aria-hidden", "true");

    for (var i = 0; i < paths.length; i++) {
      var def = paths[i];
      var node = document.createElementNS(SVG_NS, def.tag || "path");
      var keys = Object.keys(def);
      for (var j = 0; j < keys.length; j++) {
        var k = keys[j];
        if (k !== "tag") {
          node.setAttribute(k, String(def[k]));
        }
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

  function sendIpc(cmd) {
    try {
      if (window.ipc && typeof window.ipc.postMessage === "function") {
        window.ipc.postMessage(JSON.stringify(cmd));
      }
    } catch (err) {
      console.error("[G316X] IPC postMessage error:", err);
    }
  }

  function getState() {
    return appState;
  }

  function getLayout() {
    return appLayout;
  }

  function getActiveTab() {
    return activeTab;
  }

  function renderActiveTab() {
    if (!appState) return;
    var api = window.G316X || {};
    if (activeTab === "dashboard" && typeof api.renderDashboard === "function") {
      api.renderDashboard(appState, appLayout);
    } else if (activeTab === "lights" && typeof api.renderLights === "function") {
      api.renderLights(appState, appLayout);
    } else if (activeTab === "settings" && typeof api.renderSettings === "function") {
      api.renderSettings(appState);
    }
  }

  function switchTab(tabId) {
    if (!tabId) return;
    activeTab = tabId;

    var tabButtons = document.querySelectorAll(".nav-tab[data-tab]");
    tabButtons.forEach(function (btn) {
      var isActive = btn.getAttribute("data-tab") === tabId;
      btn.classList.toggle("active", isActive);
      btn.setAttribute("aria-selected", isActive ? "true" : "false");
    });

    var panes = document.querySelectorAll(".tab-pane");
    panes.forEach(function (pane) {
      pane.classList.toggle("active", pane.id === "tab-" + tabId);
    });

    renderActiveTab();
  }

  function updateHeaderPills(state) {
    var conn = (state && state.connection) || null;

    var connPill = document.getElementById("hdr-conn-pill");
    if (connPill) {
      var labelEl = connPill.querySelector(".pill-label");
      var connected = Boolean(conn && conn.connected === true);
      var hasError = Boolean(
        conn && typeof conn.lastError === "string" && conn.lastError.trim().length > 0 && !connected
      );
      connPill.classList.remove("status-pill-ok", "status-pill-err", "status-pill-warn");
      if (connected) {
        connPill.classList.add("status-pill-ok");
        if (labelEl) labelEl.textContent = t("header.connConnected");
      } else if (hasError) {
        connPill.classList.add("status-pill-err");
        if (labelEl) labelEl.textContent = t("header.connDisconnected");
      } else {
        connPill.classList.add("status-pill-warn");
        if (labelEl) labelEl.textContent = conn ? t("header.connSearching") : t("header.connWaiting");
      }
    }

    var afkPill = document.getElementById("hdr-afk-pill");
    if (afkPill) {
      var afkLabelEl = afkPill.querySelector(".pill-label");
      var isAfk = Boolean(conn && conn.isAfk);
      afkPill.classList.remove("status-pill-active", "status-pill-afk");
      if (isAfk) {
        afkPill.classList.add("status-pill-afk");
        if (afkLabelEl) afkLabelEl.textContent = t("header.afkIdle");
      } else {
        afkPill.classList.add("status-pill-active");
        if (afkLabelEl) afkLabelEl.textContent = t("header.afkActive");
      }
    }
  }

  function hideToast() {
    var banner = document.getElementById("toast-banner");
    if (banner) banner.classList.add("hidden");
    if (toastTimer) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
  }

  function renderToastIcon(isError) {
    var iconHost = document.getElementById("toast-icon");
    if (!iconHost) return;
    iconHost.textContent = "";
    if (isError) {
      iconHost.appendChild(
        createSvgIcon(
          [
            { tag: "path", d: "M8 2 1.8 13h12.4L8 2z" },
            { tag: "path", d: "M8 6.2v3.2" },
            { tag: "circle", cx: 8, cy: 11.2, r: 0.5, fill: "currentColor", stroke: "none" },
          ],
          15,
          1.7
        )
      );
    } else {
      iconHost.appendChild(
        createSvgIcon(
          [
            { tag: "circle", cx: 8, cy: 8, r: 6 },
            { tag: "path", d: "m5.5 8.1 1.7 1.7 3.3-3.5" },
          ],
          15,
          1.7
        )
      );
    }
  }

  function showToast(notice) {
    var banner = document.getElementById("toast-banner");
    var textEl = document.getElementById("toast-text");
    if (!banner || !textEl) return;

    var message = notice.text || notice.message || "";
    if (!message) return;

    var isError = notice.isError === true;
    banner.classList.remove("toast-ok", "toast-warn", "toast-err", "hidden");
    banner.classList.add(isError ? "toast-err" : "toast-ok");

    renderToastIcon(isError);
    textEl.textContent = message;

    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(hideToast, 4500);
  }

  function handleNotice(state) {
    var notice = state && state.notice;
    if (!notice || notice.id === undefined || notice.id === null) return;
    if (notice.id === lastNoticeId) return;
    lastNoticeId = notice.id;
    showToast(notice);
  }

  function installDialogLightDismissFallback() {
    if (typeof HTMLDialogElement === "undefined") return;
    if ("closedBy" in HTMLDialogElement.prototype) return;

    var outside = function (e, dialog) {
      var r = dialog.getBoundingClientRect();
      return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
    };

    var dialogs = document.querySelectorAll('dialog[closedby="any"]');
    dialogs.forEach(function (dialog) {
      var pressedOutside = false;
      dialog.addEventListener("pointerdown", function (e) {
        pressedOutside = outside(e, dialog);
      });
      dialog.addEventListener("pointerup", function (e) {
        if (pressedOutside && outside(e, dialog)) {
          dialog.close();
        }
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

  window.G316X = Object.assign(window.G316X || {}, {
    sendIpc: sendIpc,
    switchTab: switchTab,
    getState: getState,
    getLayout: getLayout,
    getActiveTab: getActiveTab,
    rgbToHex: rgbToHex,
    hexToRgb: hexToRgb,
    createSvgIcon: createSvgIcon,
    syncSliderFill: syncSliderFill,
    t: t,
    getLanguage: getLanguage,
    setLanguage: setLanguage,
  });

  window.__g316xOnLayout = function (layout) {
    appLayout = layout || null;
    if (appState) {
      renderActiveTab();
    }
  };

  window.__g316xOnState = function (state) {
    appState = state || null;
    if (appState && typeof appState.language === "string") {
      var incomingLang = normalizeLanguage(appState.language);
      if (pendingLanguage !== null) {
        var elapsed = Date.now() - pendingLanguageAt;
        if (incomingLang === pendingLanguage || elapsed >= LANG_PENDING_MS) {
          pendingLanguage = null;
          pendingLanguageAt = 0;
        }
      }
      if (pendingLanguage === null && incomingLang !== getLanguage()) {
        var mod = i18n();
        if (mod && typeof mod.setLanguage === "function") {
          mod.setLanguage(incomingLang);
        }
        syncLangSelect(incomingLang);
        saveStoredLanguage(incomingLang);
      } else if (pendingLanguage === null) {
        syncLangSelect(incomingLang);
      }
    }
    updateHeaderPills(appState);
    if (appState && appState.metadata && appState.metadata.version) {
      var verTag = document.getElementById("hdr-version-tag");
      if (verTag) {
        var verStr = "v" + String(appState.metadata.version).replace(/^v/i, "");
        if (verTag.textContent !== verStr) verTag.textContent = verStr;
      }
    }
    handleNotice(appState);
    renderActiveTab();
  };

  document.addEventListener("DOMContentLoaded", function () {
    if (initialized) return;
    initialized = true;

    var initialLang = normalizeLanguage(readStoredLanguage() || "en");
    var mod = i18n();
    if (mod && typeof mod.setLanguage === "function") {
      mod.setLanguage(initialLang, true);
    }
    syncLangSelect(initialLang);

    var langSelect = document.getElementById("lang-select");
    if (langSelect) {
      langSelect.addEventListener("change", function () {
        setLanguage(langSelect.value, true);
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
        if (action === "tray") {
          sendIpc({ type: "minimizeToTray" });
        } else if (action === "exit") {
          sendIpc({ type: "exitApp" });
        }
      });
    }

    document.querySelectorAll(".nav-tab[data-tab]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        switchTab(btn.getAttribute("data-tab"));
      });
    });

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
      if (ev.key === "1") {
        ev.preventDefault();
        switchTab("dashboard");
      } else if (ev.key === "2") {
        ev.preventDefault();
        switchTab("lights");
      } else if (ev.key === "3") {
        ev.preventDefault();
        switchTab("settings");
      }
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

    var btnExit = document.getElementById("btn-exit");
    if (btnExit) {
      btnExit.addEventListener("click", function () {
        if (exitDialog && typeof exitDialog.showModal === "function") {
          exitDialog.showModal();
        } else {
          sendIpc({ type: "exitApp" });
        }
      });
    }

    var toastBanner = document.getElementById("toast-banner");
    if (toastBanner) {
      toastBanner.addEventListener("click", hideToast);
    }

    sendIpc({ type: "ready" });
  });
})();
