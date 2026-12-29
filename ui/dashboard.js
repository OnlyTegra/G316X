(function () {
  "use strict";

  var G = (window.G316X = window.G316X || {});

  var DEFAULT_KB_ASPECT = "21.25 / 6.25";
  var MODE_ORDER = [
    "static",
    "rainbow",
    "rainbowFull",
    "starlight",
    "reactiveRipple",
    "breathing",
    "aurora",
    "heatmap",
    "scanner",
  ];

  function sendIpc(cmd) { if (G.sendIpc) G.sendIpc(cmd); }
  function t(key, params) { return window.G316X_I18N ? window.G316X_I18N.t(key, params) : key; }
  function switchTab(tabId) { if (G.switchTab) G.switchTab(tabId, true); }
  function makeIcon(paths, size) { return G.createSvgIcon ? G.createSvgIcon(paths, size || 14, 1.75) : document.createTextNode(""); }
  function unpackRgb(p) { return G.unpackRgb ? G.unpackRgb(p) : [(p >>> 16) & 255, (p >>> 8) & 255, p & 255]; }
  function packRgb(r, g, b) { return G.packRgb ? G.packRgb(r, g, b) : (((r & 255) << 16) | ((g & 255) << 8) | (b & 255)) >>> 0; }

  function el(tag, className, text) {
    var node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined && text !== null) node.textContent = text;
    return node;
  }

  function setTextIfChanged(node, text) {
    if (node && node.textContent !== text) node.textContent = text;
  }

  function formatInt(value) {
    var num = Number.isFinite(value) ? Math.floor(value) : 0;
    try { return num.toLocaleString(G.getLanguage ? G.getLanguage() : "en"); }
    catch (_) { return String(num); }
  }

  var ICON_REFRESH = [
    { tag: "path", d: "M13.5 8a5.5 5.5 0 1 1-1.6-3.9" },
    { tag: "path", d: "M13.5 2.5v3h-3" },
  ];
  var ICON_SAVE = [
    { tag: "path", d: "M3 2.5h8l2.5 2.5v8a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-9.5a1 1 0 0 1 1-1z" },
    { tag: "path", d: "M5.5 2.5v3.5h4.5V2.5M5 13.5V9.5h6v4" },
  ];
  var ICON_UPLOAD = [
    { tag: "path", d: "M8 10.5v-7M5.2 6.3 8 3.5l2.8 2.8" },
    { tag: "path", d: "M2.5 11.5v1a1 1 0 0 0 1 1h9a1 1 0 0 0 1-1v-1" },
  ];
  var ICON_FOLDER = [
    { tag: "path", d: "M2 4.2a1 1 0 0 1 1-1h3.2l1.4 1.6H13a1 1 0 0 1 1 1v6.2a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V4.2z" },
  ];
  var ICON_WARN = [
    { tag: "path", d: "M8 2 1.8 13h12.4L8 2z" },
    { tag: "path", d: "M8 6.2v3.2" },
    { tag: "circle", cx: 8, cy: 11.2, r: 0.5, fill: "currentColor", stroke: "none" },
  ];

  var refs = null;
  var lastState = null;
  var lastLayout = null;
  var i18nBound = false;

  // Dirty-checking buffers for 60Hz live mini-preview updates
  var prevKeyColors = new Uint32Array(97);
  var prevBarColors = new Uint32Array(30);
  prevKeyColors.fill(0xffffffff);
  prevBarColors.fill(0xffffffff);

  function resetDirtyBuffers() {
    prevKeyColors.fill(0xffffffff);
    prevBarColors.fill(0xffffffff);
  }

  function applyMiniColor(node, packed, isBar) {
    var rgb = unpackRgb(packed);
    var r = rgb[0], g = rgb[1], b = rgb[2];
    var peak = Math.max(r, g, b);
    if (peak <= 8) {
      node.style.removeProperty("--led-rgb");
      node.classList.remove("is-lit");
      if (isBar) node.style.backgroundColor = "";
    } else {
      node.style.setProperty("--led-rgb", r + ", " + g + ", " + b);
      node.classList.add("is-lit");
      if (isBar) node.style.backgroundColor = "rgb(" + r + "," + g + "," + b + ")";
    }
  }

  function makeTelemItem(labelKey, initialVal) {
    var wrap = el("div", "telem-item");
    var lbl = el("span", "telem-label", t(labelKey));
    var val = el("span", "telem-value tabular-nums", initialVal);
    wrap.appendChild(lbl);
    wrap.appendChild(val);
    return { root: wrap, label: lbl, value: val };
  }

  function buildSkeleton(container) {
    container.textContent = "";
    var wrapper = el("div", "dash-layout");

    // 1. Compact single-row telemetry strip
    var strip = el("section", "card telem-strip");
    var tStatus = makeTelemItem("dash.telemetry.status", "—");
    var tStatusWrap = el("span", "telem-inline");
    var statusDot = el("span", "status-dot status-dot-warn");
    var statusText = el("span", "telem-value", t("status.waiting"));
    tStatusWrap.appendChild(statusDot);
    tStatusWrap.appendChild(statusText);
    tStatus.value.replaceWith(tStatusWrap);
    tStatus.value = statusText;

    var tBackend = makeTelemItem("dash.telemetry.backend", "SDK");
    var backendBadge = el("span", "hw-badge", "SDK");
    tBackend.value.replaceWith(backendBadge);
    tBackend.value = backendBadge;

    var tFps = makeTelemItem("dash.telemetry.fps", "—");
    var tFrames = makeTelemItem("dash.telemetry.frames", "0");
    var tIdle = makeTelemItem("dash.telemetry.idle", "0 s");

    var stripActions = el("div", "telem-actions");
    var btnReconnect = el("button", "btn btn-secondary btn-sm");
    btnReconnect.type = "button";
    btnReconnect.appendChild(makeIcon(ICON_REFRESH, 14));
    var btnReconnectLabel = el("span", "", t("dash.telemetry.reconnect"));
    btnReconnect.appendChild(btnReconnectLabel);
    btnReconnect.addEventListener("click", function () { sendIpc({ type: "requestReconnect" }); });

    var btnAfkCfg = el("button", "btn btn-ghost btn-sm", t("dash.telemetry.configure"));
    btnAfkCfg.type = "button";
    btnAfkCfg.addEventListener("click", function () { switchTab("settings"); });

    stripActions.appendChild(btnReconnect);
    stripActions.appendChild(btnAfkCfg);

    strip.appendChild(tStatus.root);
    strip.appendChild(el("span", "telem-sep"));
    strip.appendChild(tBackend.root);
    strip.appendChild(el("span", "telem-sep"));
    strip.appendChild(tFps.root);
    strip.appendChild(el("span", "telem-sep"));
    strip.appendChild(tFrames.root);
    strip.appendChild(el("span", "telem-sep"));
    strip.appendChild(tIdle.root);
    strip.appendChild(stripActions);

    var alertsRow = el("div", "dash-alerts-stack");
    alertsRow.style.display = "none";
    var errAlert = el("div", "alert alert-err");
    errAlert.style.display = "none";
    errAlert.appendChild(makeIcon(ICON_WARN, 14));
    var errAlertText = el("span", "alert-text", "");
    errAlert.appendChild(errAlertText);

    var warnAlert = el("div", "alert alert-warn");
    warnAlert.style.display = "none";
    warnAlert.appendChild(makeIcon(ICON_WARN, 14));
    var warnAlertText = el("span", "alert-text", "");
    warnAlert.appendChild(warnAlertText);
    alertsRow.appendChild(errAlert);
    alertsRow.appendChild(warnAlert);

    // 2. Live Output Preview (Top-aligned 30-zone bar + 97-key matrix)
    var previewCard = el("section", "card dash-preview-card");
    var prevHead = el("div", "card-header");
    var prevTitleWrap = el("div", "card-title-group");
    var prevTitle = el("h2", "card-title", t("dash.preview.title"));
    var prevMeta = el("span", "meta-tag tabular-nums", t("dash.preview.meta", { keys: 97, zones: 30 }));
    prevTitleWrap.appendChild(prevTitle);
    prevTitleWrap.appendChild(prevMeta);

    var prevActions = el("div", "dash-header-actions");
    var barBadge = el("span", "hw-warn-badge", t("lights.bar.hidRequired"));
    barBadge.style.display = "none";
    var btnAllWave = el("button", "btn btn-secondary btn-sm", t("dash.preview.allRainbow"));
    btnAllWave.type = "button";
    btnAllWave.addEventListener("click", function () { sendIpc({ type: "setAllRainbow" }); });
    var btnOpenLights = el("button", "btn btn-primary btn-sm", t("dash.preview.openLights"));
    btnOpenLights.type = "button";
    btnOpenLights.addEventListener("click", function () { switchTab("lights"); });

    prevActions.appendChild(barBadge);
    prevActions.appendChild(btnAllWave);
    prevActions.appendChild(btnOpenLights);
    prevHead.appendChild(prevTitleWrap);
    prevHead.appendChild(prevActions);

    var deck = el("div", "mini-deck");
    var miniBar = el("div", "mini-bar");
    var miniKbInner = el("div", "mini-kb-inner");
    miniKbInner.style.aspectRatio = DEFAULT_KB_ASPECT;
    deck.appendChild(miniBar);
    deck.appendChild(miniKbInner);

    previewCard.appendChild(prevHead);
    previewCard.appendChild(deck);

    // 3. Lower 2-column row: Mode Breakdown + Profile Manager
    var lowerGrid = el("div", "dash-lower-grid");

    var modesCard = el("section", "card");
    var modesHead = el("div", "card-header");
    var modesTitle = el("h2", "card-title", t("dash.modes.title"));
    modesHead.appendChild(modesTitle);
    var modesBody = el("div", "modes-breakdown");
    var modesKeysRow = el("div", "modes-group");
    var modesKeysLabel = el("div", "modes-group-label", t("dash.modes.keys", { count: 97 }));
    var modesKeysList = el("div", "modes-chip-list");
    modesKeysRow.appendChild(modesKeysLabel);
    modesKeysRow.appendChild(modesKeysList);

    var modesBarRow = el("div", "modes-group");
    var modesBarLabel = el("div", "modes-group-label", t("dash.modes.bar", { count: 30 }));
    var modesBarList = el("div", "modes-chip-list");
    modesBarRow.appendChild(modesBarLabel);
    modesBarRow.appendChild(modesBarList);

    modesBody.appendChild(modesKeysRow);
    modesBody.appendChild(modesBarRow);
    modesCard.appendChild(modesHead);
    modesCard.appendChild(modesBody);

    var cfgCard = el("section", "card");
    var cfgHead = el("div", "card-header");
    var cfgTitle = el("h2", "card-title", t("dash.cfg.title"));
    var cfgBusy = el("span", "meta-tag", t("dash.cfg.busy"));
    cfgBusy.style.display = "none";
    cfgHead.appendChild(cfgTitle);
    cfgHead.appendChild(cfgBusy);

    var cfgBtns = el("div", "dash-btn-row");
    var btnSave = el("button", "btn btn-primary btn-sm");
    btnSave.type = "button";
    btnSave.appendChild(makeIcon(ICON_SAVE, 14));
    var btnSaveLabel = el("span", "", t("dash.cfg.save"));
    btnSave.appendChild(btnSaveLabel);
    btnSave.addEventListener("click", function () { sendIpc({ type: "saveJsonDefault" }); });

    var btnSaveAs = el("button", "btn btn-secondary btn-sm", t("dash.cfg.saveAs"));
    btnSaveAs.type = "button";
    btnSaveAs.addEventListener("click", function () { sendIpc({ type: "saveJsonAs" }); });

    var btnLoad = el("button", "btn btn-secondary btn-sm");
    btnLoad.type = "button";
    btnLoad.appendChild(makeIcon(ICON_UPLOAD, 14));
    var btnLoadLabel = el("span", "", t("dash.cfg.load"));
    btnLoad.appendChild(btnLoadLabel);
    btnLoad.addEventListener("click", function () { sendIpc({ type: "loadJsonDefault" }); });

    var btnLoadDlg = el("button", "btn btn-secondary btn-sm");
    btnLoadDlg.type = "button";
    btnLoadDlg.appendChild(makeIcon(ICON_FOLDER, 14));
    var btnLoadDlgLabel = el("span", "", t("dash.cfg.loadDialog"));
    btnLoadDlg.appendChild(btnLoadDlgLabel);
    btnLoadDlg.addEventListener("click", function () { sendIpc({ type: "loadJsonDialog" }); });

    cfgBtns.appendChild(btnSave);
    cfgBtns.appendChild(btnSaveAs);
    cfgBtns.appendChild(btnLoad);
    cfgBtns.appendChild(btnLoadDlg);

    var cfgFeedback = el("div", "alert alert-ok");
    cfgFeedback.style.display = "none";
    var cfgFeedbackText = el("span", "alert-text", "");
    cfgFeedback.appendChild(cfgFeedbackText);

    var pathWell = el("div", "path-well");
    pathWell.style.display = "none";
    var pathLabel = el("span", "path-well-label", t("dash.cfg.activePath"));
    var pathValue = el("span", "mono path-well-value", "");
    pathWell.appendChild(pathLabel);
    pathWell.appendChild(pathValue);

    var lastSavedRow = el("div", "dash-meta-line");
    lastSavedRow.style.display = "none";
    var lastSavedLabel = el("span", "telem-label", t("dash.cfg.lastSaved"));
    var lastSavedVal = el("span", "mono tabular-nums", "");
    lastSavedRow.appendChild(lastSavedLabel);
    lastSavedRow.appendChild(lastSavedVal);

    cfgCard.appendChild(cfgHead);
    cfgCard.appendChild(cfgBtns);
    cfgCard.appendChild(cfgFeedback);
    cfgCard.appendChild(pathWell);
    cfgCard.appendChild(lastSavedRow);

    lowerGrid.appendChild(modesCard);
    lowerGrid.appendChild(cfgCard);

    wrapper.appendChild(strip);
    wrapper.appendChild(alertsRow);
    wrapper.appendChild(previewCard);
    wrapper.appendChild(lowerGrid);
    container.appendChild(wrapper);

    refs = {
      container: container,
      tStatus: tStatus,
      statusDot: statusDot,
      statusText: statusText,
      tBackend: tBackend,
      backendBadge: backendBadge,
      tFps: tFps,
      tFrames: tFrames,
      tIdle: tIdle,
      btnReconnectLabel: btnReconnectLabel,
      btnAfkCfg: btnAfkCfg,
      alertsRow: alertsRow,
      errAlert: errAlert, errAlertText: errAlertText,
      warnAlert: warnAlert, warnAlertText: warnAlertText,
      prevTitle: prevTitle, prevMeta: prevMeta,
      barBadge: barBadge,
      btnAllWave: btnAllWave, btnOpenLights: btnOpenLights,
      miniBar: miniBar, miniKbInner: miniKbInner,
      miniKeys: [], miniZones: [],
      layoutSig: "",
      modesTitle: modesTitle,
      modesKeysLabel: modesKeysLabel, modesKeysList: modesKeysList,
      modesBarLabel: modesBarLabel, modesBarList: modesBarList,
      modesSig: "",
      cfgTitle: cfgTitle, cfgBusy: cfgBusy,
      cfgButtons: [btnSave, btnSaveAs, btnLoad, btnLoadDlg],
      btnSaveLabel: btnSaveLabel, btnSaveAs: btnSaveAs,
      btnLoadLabel: btnLoadLabel, btnLoadDlgLabel: btnLoadDlgLabel,
      cfgFeedback: cfgFeedback, cfgFeedbackText: cfgFeedbackText,
      pathWell: pathWell, pathLabel: pathLabel, pathValue: pathValue,
      lastSavedRow: lastSavedRow, lastSavedLabel: lastSavedLabel, lastSavedVal: lastSavedVal,
    };

    if (!i18nBound && window.G316X_I18N && window.G316X_I18N.onChange) {
      i18nBound = true;
      window.G316X_I18N.onChange(applyDashboardTranslations);
    }
  }

  function applyDashboardTranslations() {
    if (!refs) return;
    setTextIfChanged(refs.tStatus.label, t("dash.telemetry.status"));
    setTextIfChanged(refs.tBackend.label, t("dash.telemetry.backend"));
    setTextIfChanged(refs.tFps.label, t("dash.telemetry.fps"));
    setTextIfChanged(refs.tFrames.label, t("dash.telemetry.frames"));
    setTextIfChanged(refs.tIdle.label, t("dash.telemetry.idle"));
    setTextIfChanged(refs.btnReconnectLabel, t("dash.telemetry.reconnect"));
    setTextIfChanged(refs.btnAfkCfg, t("dash.telemetry.configure"));
    setTextIfChanged(refs.prevTitle, t("dash.preview.title"));
    setTextIfChanged(refs.barBadge, t("lights.bar.hidRequired"));
    setTextIfChanged(refs.btnAllWave, t("dash.preview.allRainbow"));
    setTextIfChanged(refs.btnOpenLights, t("dash.preview.openLights"));
    setTextIfChanged(refs.modesTitle, t("dash.modes.title"));
    setTextIfChanged(refs.cfgTitle, t("dash.cfg.title"));
    setTextIfChanged(refs.cfgBusy, t("dash.cfg.busy"));
    setTextIfChanged(refs.btnSaveLabel, t("dash.cfg.save"));
    setTextIfChanged(refs.btnSaveAs, t("dash.cfg.saveAs"));
    setTextIfChanged(refs.btnLoadLabel, t("dash.cfg.load"));
    setTextIfChanged(refs.btnLoadDlgLabel, t("dash.cfg.loadDialog"));
    setTextIfChanged(refs.pathLabel, t("dash.cfg.activePath"));
    setTextIfChanged(refs.lastSavedLabel, t("dash.cfg.lastSaved"));
    refs.modesSig = "";
    if (lastState) G.renderDashboard(lastState, lastLayout);
  }

  function ensureMiniLayout(layout) {
    if (!refs || !layout) return;
    var keys = Array.isArray(layout.keys) ? layout.keys : [];
    var zones = Array.isArray(layout.lightBar) ? layout.lightBar : [];
    var gridW = Number(layout.gridWidth) > 0 ? Number(layout.gridWidth) : 21.25;
    var gridH = Number(layout.gridHeight) > 0 ? Number(layout.gridHeight) : 6.25;
    var sig = gridW + "x" + gridH + ":" + keys.length + ":" + zones.length;
    if (refs.layoutSig === sig) return;
    refs.layoutSig = sig;
    resetDirtyBuffers();

    refs.miniKbInner.style.aspectRatio = gridW + " / " + gridH;
    setTextIfChanged(refs.prevMeta, t("dash.preview.meta", { keys: keys.length, zones: zones.length }));

    // Top-aligned 30-zone bar
    refs.miniBar.textContent = "";
    refs.miniZones = [];
    var sorted = zones.slice().sort(function (a, b) {
      return (a.zoneIndex || 0) - (b.zoneIndex || 0);
    });
    for (var j = 0; j < sorted.length; j++) {
      var z = sorted[j];
      var zEl = el("div", "mini-zone");
      refs.miniBar.appendChild(zEl);
      refs.miniZones[typeof z.zoneIndex === "number" ? z.zoneIndex : j] = zEl;
    }

    // 97-key matrix
    refs.miniKbInner.textContent = "";
    refs.miniKeys = [];
    for (var i = 0; i < keys.length; i++) {
      var k = keys[i];
      var r = Array.isArray(k.uiRect) ? k.uiRect : [0, 0, 1, 1];
      var kEl = el("div", "mini-key");
      kEl.style.left = ((r[0] / gridW) * 100).toFixed(3) + "%";
      kEl.style.top = ((r[1] / gridH) * 100).toFixed(3) + "%";
      kEl.style.width = ((r[2] / gridW) * 100).toFixed(3) + "%";
      kEl.style.height = ((r[3] / gridH) * 100).toFixed(3) + "%";
      refs.miniKbInner.appendChild(kEl);
      refs.miniKeys[typeof k.index === "number" ? k.index : i] = kEl;
    }
  }

  function tallyByMode(modes) {
    var map = {};
    if (!Array.isArray(modes)) return map;
    for (var i = 0; i < modes.length; i++) {
      var m = modes[i];
      var k = m && m.type ? m.type : "static";
      map[k] = (map[k] || 0) + 1;
    }
    return map;
  }

  function renderModeChips(host, byModeMap) {
    host.textContent = "";
    var any = false;
    MODE_ORDER.forEach(function (modeName) {
      var cnt = Number(byModeMap && byModeMap[modeName]) || 0;
      if (cnt <= 0) return;
      any = true;
      var chip = el("span", "mode-chip");
      chip.appendChild(el("span", "mode-chip-name", t("lights.mode." + modeName)));
      chip.appendChild(el("span", "mode-chip-count tabular-nums", String(cnt)));
      host.appendChild(chip);
    });
    if (!any) {
      host.appendChild(el("span", "muted-note", t("dash.modes.empty")));
    }
  }

  G.applyDashboardFrame = function (frame) {
    if (!refs || !frame) return;
    if (frame.keys) {
      for (var i = 0; i < Math.min(97, frame.keys.length); i++) {
        var next = frame.keys[i] >>> 0;
        if (prevKeyColors[i] !== next) {
          prevKeyColors[i] = next;
          var kNode = refs.miniKeys[i];
          if (kNode) applyMiniColor(kNode, next, false);
        }
      }
    }
    if (frame.bar) {
      for (var j = 0; j < Math.min(30, frame.bar.length); j++) {
        var nextB = frame.bar[j] >>> 0;
        if (prevBarColors[j] !== nextB) {
          prevBarColors[j] = nextB;
          var zNode = refs.miniZones[j];
          if (zNode) applyMiniColor(zNode, nextB, true);
        }
      }
    }
    if (typeof frame.fps === "number") {
      setTextIfChanged(refs.tFps.value, frame.fps > 0 ? Math.round(frame.fps) + " FPS" : "—");
    }
    if (typeof frame.framesSent === "number") {
      setTextIfChanged(refs.tFrames.value, formatInt(frame.framesSent));
    }
  };

  G.renderDashboard = function (state, layout) {
    var container = document.getElementById("tab-dashboard");
    if (!container || !state) return;
    lastState = state;
    lastLayout = layout || lastLayout;
    if (!refs || !container.contains(refs.statusDot)) buildSkeleton(container);
    ensureMiniLayout(lastLayout);

    // Telemetry strip
    var conn = state.connection || {};
    var connected = Boolean(conn.connected);
    var hasErr = Boolean(conn.lastError && !connected);
    refs.statusDot.className = "status-dot " + (connected ? "status-dot-ok" : hasErr ? "status-dot-err" : "status-dot-warn");
    setTextIfChanged(refs.statusText, conn.statusMessage || (connected ? t("status.connected") : t("status.disconnected")));

    var backendMode = conn.backendMode === "lamp_array"
      ? "lamp_array"
      : conn.backendMode === "hid"
        ? "hid"
        : "sdk";
    setTextIfChanged(
      refs.backendBadge,
      backendMode === "lamp_array"
        ? t("status.backendLampArray")
        : backendMode === "hid"
          ? t("status.backendHid")
          : t("status.backendSdk")
    );
    refs.backendBadge.classList.toggle("hw-badge-lamp", backendMode === "lamp_array");
    refs.backendBadge.classList.toggle("hw-badge-hid", backendMode === "hid");

    var fps = Number(conn.actualFps);
    setTextIfChanged(refs.tFps.value, Number.isFinite(fps) && fps > 0 ? Math.round(fps) + " FPS" : "—");
    setTextIfChanged(refs.tFrames.value, formatInt(conn.framesSent || 0));

    var idleSecs = Math.max(0, Math.floor(Number(conn.idleSecs) || 0));
    setTextIfChanged(refs.tIdle.value, conn.isAfk ? t("status.afk") + " · " + idleSecs + "s" : idleSecs + "s");

    // Hardware bar support badge
    refs.barBadge.style.display = conn.lightbarSupported === false ? "" : "none";

    // Errors / warnings
    var showErr = Boolean(conn.lastError);
    var showWarn = Boolean(conn.conflictWarning);
    refs.alertsRow.style.display = showErr || showWarn ? "" : "none";
    refs.errAlert.style.display = showErr ? "" : "none";
    if (showErr) setTextIfChanged(refs.errAlertText, String(conn.lastError));
    refs.warnAlert.style.display = showWarn ? "" : "none";
    if (showWarn) setTextIfChanged(refs.warnAlertText, String(conn.conflictWarning));

    // Mode breakdown (prefer backend keyByMode / barByMode)
    var counts = state.counts || {};
    var keyByMode = counts.keyByMode && typeof counts.keyByMode === "object"
      ? counts.keyByMode
      : tallyByMode(state.keyModes);
    var barByMode = counts.barByMode && typeof counts.barByMode === "object"
      ? counts.barByMode
      : tallyByMode(state.barModes);
    var modesSig = JSON.stringify(keyByMode) + "|" + JSON.stringify(barByMode);
    if (refs.modesSig !== modesSig) {
      refs.modesSig = modesSig;
      var kTotal = Array.isArray(state.keyModes) ? state.keyModes.length : 97;
      var bTotal = Array.isArray(state.barModes) ? state.barModes.length : 30;
      setTextIfChanged(refs.modesKeysLabel, t("dash.modes.keys", { count: kTotal }));
      setTextIfChanged(refs.modesBarLabel, t("dash.modes.bar", { count: bTotal }));
      renderModeChips(refs.modesKeysList, keyByMode);
      renderModeChips(refs.modesBarList, barByMode);
    }

    // Profile manager
    var busy = state.fileOpBusy === true;
    refs.cfgBusy.style.display = busy ? "" : "none";
    for (var i = 0; i < refs.cfgButtons.length; i++) refs.cfgButtons[i].disabled = busy;

    var fb = state.configFeedback || {};
    if (fb.lastMessage) {
      refs.cfgFeedback.style.display = "";
      refs.cfgFeedback.classList.toggle("alert-err", Boolean(fb.lastIsError));
      refs.cfgFeedback.classList.toggle("alert-ok", !fb.lastIsError);
      setTextIfChanged(refs.cfgFeedbackText, String(fb.lastMessage));
    } else {
      refs.cfgFeedback.style.display = "none";
    }

    var cfgPath = typeof state.configPath === "string" ? state.configPath.trim() : "";
    if (cfgPath) {
      refs.pathWell.style.display = "";
      setTextIfChanged(refs.pathValue, cfgPath);
    } else {
      refs.pathWell.style.display = "none";
    }

    if (fb.lastSavedPath) {
      refs.lastSavedRow.style.display = "";
      setTextIfChanged(refs.lastSavedVal, fb.lastSavedPath + (fb.lastSavedTime ? " · " + fb.lastSavedTime : ""));
    } else {
      refs.lastSavedRow.style.display = "none";
    }

    // Fallback frame paint from AppStatePayload if keyColors/barColors are present
    if (Array.isArray(state.keyColors) && state.keyColors.length > 0) {
      for (var k = 0; k < Math.min(97, state.keyColors.length); k++) {
        var kc = state.keyColors[k];
        if (!Array.isArray(kc) || kc.length < 3) continue;
        var kp = packRgb(kc[0], kc[1], kc[2]);
        if (prevKeyColors[k] !== kp) {
          prevKeyColors[k] = kp;
          var kn = refs.miniKeys[k];
          if (kn) applyMiniColor(kn, kp, false);
        }
      }
    }
    if (Array.isArray(state.barColors) && state.barColors.length > 0) {
      for (var b = 0; b < Math.min(30, state.barColors.length); b++) {
        var bc = state.barColors[b];
        if (!Array.isArray(bc) || bc.length < 3) continue;
        var bp = packRgb(bc[0], bc[1], bc[2]);
        if (prevBarColors[b] !== bp) {
          prevBarColors[b] = bp;
          var bn = refs.miniZones[b];
          if (bn) applyMiniColor(bn, bp, true);
        }
      }
    }
  };
})();
