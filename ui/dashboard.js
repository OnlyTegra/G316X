(function () {
  "use strict";

  window.G316X = window.G316X || {};

  const MAX_SWATCHES = 12;
  const DEFAULT_KB_ASPECT = "21.25 / 6.25";

  function sendIpc(cmd) {
    if (window.G316X && typeof window.G316X.sendIpc === "function") {
      window.G316X.sendIpc(cmd);
    }
  }

  function t(key, params) {
    if (window.G316X_I18N && typeof window.G316X_I18N.t === "function") {
      return window.G316X_I18N.t(key, params);
    }
    return key;
  }

  function getLang() {
    if (window.G316X_I18N && typeof window.G316X_I18N.getLanguage === "function") {
      return window.G316X_I18N.getLanguage();
    }
    return "en";
  }

  function switchTab(tabId) {
    if (window.G316X && typeof window.G316X.switchTab === "function") {
      window.G316X.switchTab(tabId);
    }
  }

  function icon(paths, size, strokeWidth) {
    if (window.G316X && typeof window.G316X.createSvgIcon === "function") {
      return window.G316X.createSvgIcon(paths, size || 15, strokeWidth || 1.7);
    }
    return document.createTextNode("");
  }

  function rgbToHex(r, g, b) {
    if (window.G316X && typeof window.G316X.rgbToHex === "function") {
      return window.G316X.rgbToHex(r, g, b);
    }
    const toHex = function (v) {
      return Math.max(0, Math.min(255, v | 0)).toString(16).padStart(2, "0");
    };
    return ("#" + toHex(r) + toHex(g) + toHex(b)).toUpperCase();
  }

  function el(tag, className, text) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined && text !== null) node.textContent = text;
    return node;
  }

  function setTextIfChanged(node, text) {
    if (node.textContent !== text) {
      node.textContent = text;
    }
  }

  function formatInt(value) {
    const num = Number.isFinite(value) ? Math.floor(value) : 0;
    try {
      return num.toLocaleString(getLang());
    } catch (_) {
      return String(num);
    }
  }

  function clampByte(v) {
    const n = Number(v);
    if (!Number.isFinite(n)) return 0;
    return Math.max(0, Math.min(255, Math.round(n)));
  }

  function makeIconButton(className, label, iconPaths, onClick) {
    const btn = el("button", className);
    btn.type = "button";
    btn.appendChild(icon(iconPaths, 14, 1.75));
    const span = el("span", "", label);
    btn.appendChild(span);
    btn._labelEl = span;
    if (onClick) btn.addEventListener("click", onClick);
    return btn;
  }

  function makeAlert(variantClass, iconPaths) {
    const box = el("div", "alert " + variantClass);
    box.style.display = "none";
    const icoWrap = el("span", "alert-icon");
    icoWrap.appendChild(icon(iconPaths, 14, 1.75));
    const textSpan = el("span", "alert-text", "");
    box.appendChild(icoWrap);
    box.appendChild(textSpan);
    return { root: box, iconWrap: icoWrap, text: textSpan, lastKind: "" };
  }

  function setFeedbackAlert(alertRef, message, isErr) {
    if (!message) {
      alertRef.root.style.display = "none";
      return;
    }
    alertRef.root.style.display = "";
    alertRef.root.classList.toggle("alert-err", isErr);
    alertRef.root.classList.toggle("alert-ok", !isErr);
    const kind = isErr ? "err" : "ok";
    if (alertRef.lastKind !== kind) {
      alertRef.lastKind = kind;
      alertRef.iconWrap.textContent = "";
      alertRef.iconWrap.appendChild(
        icon(
          isErr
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
    setTextIfChanged(alertRef.text, String(message));
  }

  function applyLiveColorStyle(node, color, isRainbow) {
    const r = Array.isArray(color) && color.length >= 3 ? clampByte(color[0]) : 0;
    const g = Array.isArray(color) && color.length >= 3 ? clampByte(color[1]) : 0;
    const b = Array.isArray(color) && color.length >= 3 ? clampByte(color[2]) : 0;
    const peak = Math.max(r, g, b);

    if (peak <= 10) {
      node.style.backgroundColor = "";
      node.style.borderColor = isRainbow ? "rgba(255, 255, 255, 0.36)" : "";
      node.style.boxShadow = "";
      return;
    }

    node.style.backgroundColor = "rgb(" + r + ", " + g + ", " + b + ")";
    node.style.borderColor = isRainbow
      ? "rgba(255, 255, 255, 0.42)"
      : "rgba(" + r + ", " + g + ", " + b + ", 0.72)";
    node.style.boxShadow =
      "0 0 6px rgba(" + r + ", " + g + ", " + b + ", " + (isRainbow ? "0.35" : "0.26") + ")";
  }

  function makeStatBox(label, isCompact) {
    const box = el("div", "dash-stat");
    const lbl = el("span", "dash-stat-label", label);
    const val = el(
      "span",
      isCompact ? "dash-stat-value is-compact tabular-nums" : "dash-stat-value tabular-nums",
      "0"
    );
    box.appendChild(lbl);
    box.appendChild(val);
    return { root: box, label: lbl, value: val };
  }

  function isDynamicMode(mode) {
    if (!mode || typeof mode !== "object") return false;
    return (
      mode.type === "rainbow" ||
      mode.type === "rainbowFull" ||
      mode.type === "starlight" ||
      mode.type === "reactiveRipple"
    );
  }

  function countModes(modes) {
    let staticCount = 0;
    let rainbowCount = 0;
    if (Array.isArray(modes)) {
      for (let i = 0; i < modes.length; i++) {
        const m = modes[i];
        if (!m) continue;
        if (isDynamicMode(m)) rainbowCount++;
        else if (m.type === "static") staticCount++;
      }
    }
    return { staticCount: staticCount, rainbowCount: rainbowCount };
  }

  const ICON_REFRESH = [
    { tag: "path", d: "M13.5 8a5.5 5.5 0 1 1-1.6-3.9" },
    { tag: "path", d: "M13.5 2.5v3h-3" },
  ];

  const ICON_SAVE = [
    { tag: "path", d: "M3 2.5h8l2.5 2.5v8a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-9.5a1 1 0 0 1 1-1z" },
    { tag: "path", d: "M5.5 2.5v3.5h4.5V2.5" },
    { tag: "path", d: "M5 13.5V9.5h6v4" },
  ];

  const ICON_UPLOAD = [
    { tag: "path", d: "M8 10.5v-7" },
    { tag: "path", d: "m5.2 6.3 2.8-2.8 2.8 2.8" },
    { tag: "path", d: "M2.5 11.5v1a1 1 0 0 0 1 1h9a1 1 0 0 0 1-1v-1" },
  ];

  const ICON_FOLDER = [
    { tag: "path", d: "M2 4.2a1 1 0 0 1 1-1h3.2l1.4 1.6H13a1 1 0 0 1 1 1v6.2a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V4.2z" },
  ];

  const ICON_WARN = [
    { tag: "path", d: "M8 2 1.8 13h12.4L8 2z" },
    { tag: "path", d: "M8 6.2v3.2" },
    { tag: "circle", cx: 8, cy: 11.2, r: 0.5, fill: "currentColor", stroke: "none" },
  ];

  const ICON_KEYBOARD = [
    { tag: "rect", x: 1.5, y: 4, width: 13, height: 8, rx: 1.5 },
    { tag: "path", d: "M4 7h1M7.5 7h1M11 7h1M4.5 9.5h7" },
  ];

  const ICON_CLOCK = [
    { tag: "circle", cx: 8, cy: 8, r: 6 },
    { tag: "path", d: "M8 4.8v3.4l2.2 1.4" },
  ];

  const ICON_FILE = [
    { tag: "path", d: "M4 2h5.2l3.3 3.3V13a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1z" },
    { tag: "path", d: "M9 2v3.5h3.5" },
  ];

  let refs = null;
  let lastState = null;
  let lastLayout = null;
  let i18nBound = false;

  function applyDashboardTranslations() {
    if (!refs) return;
    setTextIfChanged(refs.connTitle, t("dash.conn.title"));
    setTextIfChanged(refs.reconnectBtn._labelEl, t("dash.conn.reconnect"));
    setTextIfChanged(refs.framesLabel, t("dash.conn.framesSent"));

    setTextIfChanged(refs.afkTitle, t("dash.afk.title"));
    setTextIfChanged(refs.idleLabel, t("dash.afk.idle"));
    setTextIfChanged(refs.autoAfkLabel, t("dash.afk.autoAfk"));
    setTextIfChanged(refs.afkFooterLabel, t("dash.afk.footer"));
    setTextIfChanged(refs.afkConfigBtn, t("dash.afk.configure"));

    setTextIfChanged(refs.sumTitle, t("dash.sum.title"));
    setTextIfChanged(refs.btnOpenLights._labelEl, t("dash.sum.openLights"));
    setTextIfChanged(refs.btnAllRainbowLabel, t("dash.sum.allRainbow"));
    setTextIfChanged(refs.previewLabel, t("dash.sum.previewLabel"));
    setTextIfChanged(refs.statKeyStaticLabel, t("dash.sum.statKeyStatic"));
    setTextIfChanged(refs.statKeyRainbowLabel, t("dash.sum.statKeyRainbow"));
    setTextIfChanged(refs.statBarStaticLabel, t("dash.sum.statBarStatic"));
    setTextIfChanged(refs.statBarRainbowLabel, t("dash.sum.statBarRainbow"));
    setTextIfChanged(refs.swatchTitle, t("dash.sum.paletteTitle"));

    setTextIfChanged(refs.cfgTitle, t("dash.cfg.title"));
    setTextIfChanged(refs.cfgBusyLabel, t("dash.cfg.busy"));
    setTextIfChanged(refs.btnSaveDefault._labelEl, t("dash.cfg.save"));
    setTextIfChanged(refs.btnSaveAs._labelEl, t("dash.cfg.saveAs"));
    setTextIfChanged(refs.btnLoadDefault._labelEl, t("dash.cfg.load"));
    setTextIfChanged(refs.btnLoadDialog._labelEl, t("dash.cfg.loadDialog"));
    setTextIfChanged(refs.pathLabel, t("dash.cfg.activePath"));
    setTextIfChanged(refs.lastFileLabel, t("dash.cfg.lastFile"));
    setTextIfChanged(refs.lastTimeLabel, t("dash.cfg.time"));

    const keyCount = refs.miniKeys.length;
    const zoneCount = refs.miniZones.length;
    if (keyCount > 0 || zoneCount > 0) {
      setTextIfChanged(
        refs.previewMeta,
        t("dash.sum.previewMeta", { keys: keyCount, zones: zoneCount })
      );
    }

    refs.swatchSignature = "";
    if (lastState) {
      window.G316X.renderDashboard(lastState, lastLayout);
    }
  }

  function buildSkeleton(container) {
    container.textContent = "";

    const wrapper = el("div", "dash-layout");

    // =========================================================================
    // 1. TOP ROW – 2 STATUS CARDS (.grid-2)
    // =========================================================================
    const topGrid = el("div", "grid-2");

    // Card: HID++ Connection
    const connCard = el("div", "card");
    const connHeader = el("div", "card-header");
    const connTitleWrap = el("div", "dash-title-wrap");
    const statusDot = el("span", "status-dot");
    const connTitle = el("h3", "card-title", t("dash.conn.title"));
    connTitleWrap.appendChild(statusDot);
    connTitleWrap.appendChild(connTitle);

    const reconnectBtn = makeIconButton(
      "btn btn-secondary btn-sm",
      t("dash.conn.reconnect"),
      ICON_REFRESH,
      function () {
        sendIpc({ type: "requestReconnect" });
      }
    );

    connHeader.appendChild(connTitleWrap);
    connHeader.appendChild(reconnectBtn);

    const statusMessage = el("div", "dash-status-msg", t("dash.conn.waiting"));

    const framesRow = el("div", "dash-meta-row");
    const framesItem = el("div", "dash-meta-item");
    const framesLabel = el("span", "dash-meta-label", t("dash.conn.framesSent"));
    framesItem.appendChild(framesLabel);
    const framesValue = el("span", "mono tabular-nums dash-meta-value", "0");
    framesItem.appendChild(framesValue);
    framesRow.appendChild(framesItem);

    const alertsStack = el("div", "dash-alerts-stack");
    alertsStack.style.display = "none";
    const errorAlert = makeAlert("alert-err", ICON_WARN);
    const warningAlert = makeAlert("alert-warn", ICON_WARN);
    alertsStack.appendChild(errorAlert.root);
    alertsStack.appendChild(warningAlert.root);

    connCard.appendChild(connHeader);
    connCard.appendChild(statusMessage);
    connCard.appendChild(framesRow);
    connCard.appendChild(alertsStack);

    // Card: Activity & AFK Status
    const afkCard = el("div", "card");
    const afkHeader = el("div", "card-header");
    const afkTitleGroup = el("div", "card-title-group");
    const afkIco = icon(ICON_CLOCK, 15, 1.7);
    afkIco.classList.add("card-icon");
    afkTitleGroup.appendChild(afkIco);
    const afkTitle = el("h3", "card-title", t("dash.afk.title"));
    afkTitleGroup.appendChild(afkTitle);
    const afkBadge = el("span", "badge badge-active", t("header.afkActive"));
    afkHeader.appendChild(afkTitleGroup);
    afkHeader.appendChild(afkBadge);

    const afkGrid = el("div", "dash-afk-grid");
    const idleBox = makeStatBox(t("dash.afk.idle"), false);
    idleBox.value.textContent = "0 s";
    const autoAfkBox = makeStatBox(t("dash.afk.autoAfk"), true);
    autoAfkBox.value.textContent = t("dash.afk.disabled");
    afkGrid.appendChild(idleBox.root);
    afkGrid.appendChild(autoAfkBox.root);

    const afkFooter = el("div", "dash-afk-footer");
    const afkFooterLabel = el("span", "", t("dash.afk.footer"));
    afkFooter.appendChild(afkFooterLabel);
    const afkConfigBtn = el("button", "btn btn-ghost btn-sm", t("dash.afk.configure"));
    afkConfigBtn.type = "button";
    afkConfigBtn.addEventListener("click", function () {
      switchTab("settings");
    });
    afkFooter.appendChild(afkConfigBtn);

    afkCard.appendChild(afkHeader);
    afkCard.appendChild(afkGrid);
    afkCard.appendChild(afkFooter);

    topGrid.appendChild(connCard);
    topGrid.appendChild(afkCard);

    // =========================================================================
    // 2. KEYS & COLORS SUMMARY (.card)
    // =========================================================================
    const sumCard = el("div", "card");
    const sumHeader = el("div", "card-header");
    const sumTitleGroup = el("div", "card-title-group");
    const sumIco = icon(ICON_KEYBOARD, 15, 1.7);
    sumIco.classList.add("card-icon");
    sumTitleGroup.appendChild(sumIco);
    const sumTitle = el("h3", "card-title", t("dash.sum.title"));
    sumTitleGroup.appendChild(sumTitle);

    const sumActions = el("div", "dash-sum-actions");
    const btnOpenLights = makeIconButton(
      "btn btn-secondary btn-sm",
      t("dash.sum.openLights"),
      ICON_KEYBOARD,
      function () {
        switchTab("lights");
      }
    );

    const btnAllRainbow = el("button", "btn btn-rainbow btn-sm");
    btnAllRainbow.type = "button";
    btnAllRainbow.appendChild(el("span", "spectral-dot"));
    const btnAllRainbowLabel = el("span", "", t("dash.sum.allRainbow"));
    btnAllRainbow.appendChild(btnAllRainbowLabel);
    btnAllRainbow.addEventListener("click", function () {
      sendIpc({ type: "setAllRainbow" });
    });

    sumActions.appendChild(btnOpenLights);
    sumActions.appendChild(btnAllRainbow);

    sumHeader.appendChild(sumTitleGroup);
    sumHeader.appendChild(sumActions);

    const summaryGrid = el("div", "dash-summary-grid");

    // Left column: live mini-keyboard + light bar preview
    const previewWrap = el("div", "dash-preview-wrap");
    const previewHead = el("div", "preview-header");
    const previewLabel = el("span", "preview-label", t("dash.sum.previewLabel"));
    previewHead.appendChild(previewLabel);
    const previewMeta = el(
      "span",
      "preview-meta tabular-nums",
      t("dash.sum.previewMeta", { keys: 97, zones: 30 })
    );
    previewHead.appendChild(previewMeta);

    const miniKb = el("div", "mini-kb");
    const miniKbInner = el("div", "mini-kb-inner");
    miniKbInner.style.aspectRatio = DEFAULT_KB_ASPECT;
    miniKb.appendChild(miniKbInner);

    const miniBar = el("div", "mini-bar");
    previewWrap.appendChild(previewHead);
    previewWrap.appendChild(miniKb);
    previewWrap.appendChild(miniBar);

    // Right column: 2x2 counters + ratio bar + distinct swatches
    const summarySide = el("div", "dash-summary-side");

    const statsGrid = el("div", "dash-stats-grid");
    const statKeyStatic = makeStatBox(t("dash.sum.statKeyStatic"), false);
    const statKeyRainbow = makeStatBox(t("dash.sum.statKeyRainbow"), false);
    const statBarStatic = makeStatBox(t("dash.sum.statBarStatic"), false);
    const statBarRainbow = makeStatBox(t("dash.sum.statBarRainbow"), false);

    statsGrid.appendChild(statKeyStatic.root);
    statsGrid.appendChild(statKeyRainbow.root);
    statsGrid.appendChild(statBarStatic.root);
    statsGrid.appendChild(statBarRainbow.root);

    // Combined Static vs Rainbow proportional ratio bar
    const ratioWrap = el("div", "ratio-wrap");
    const ratioLabels = el("div", "ratio-labels");
    const ratioStaticLabel = el("span", "", t("dash.sum.ratioStatic", { count: 0, pct: 0 }));
    const ratioRainbowLabel = el("span", "", t("dash.sum.ratioRainbow", { count: 0, pct: 0 }));
    ratioLabels.appendChild(ratioStaticLabel);
    ratioLabels.appendChild(ratioRainbowLabel);

    const ratioBar = el("div", "ratio-bar");
    const ratioStaticSeg = el("div", "ratio-seg ratio-static");
    ratioStaticSeg.style.width = "0%";
    const ratioRainbowSeg = el("div", "ratio-seg ratio-rainbow");
    ratioRainbowSeg.style.width = "0%";
    ratioBar.appendChild(ratioStaticSeg);
    ratioBar.appendChild(ratioRainbowSeg);

    ratioWrap.appendChild(ratioLabels);
    ratioWrap.appendChild(ratioBar);

    // Distinct configured color palette breakdown
    const swatchSection = el("div", "swatch-section");
    const swatchTitle = el("div", "swatch-title", t("dash.sum.paletteTitle"));
    const swatchList = el("div", "swatch-list");
    swatchSection.appendChild(swatchTitle);
    swatchSection.appendChild(swatchList);

    summarySide.appendChild(statsGrid);
    summarySide.appendChild(ratioWrap);
    summarySide.appendChild(swatchSection);

    summaryGrid.appendChild(previewWrap);
    summaryGrid.appendChild(summarySide);

    sumCard.appendChild(sumHeader);
    sumCard.appendChild(summaryGrid);

    // =========================================================================
    // 3. CONFIGURATION WIDGET (.card)
    // =========================================================================
    const cfgCard = el("div", "card cfg-card");
    const cfgHeader = el("div", "card-header");
    const cfgTitleGroup = el("div", "card-title-group");
    const cfgIco = icon(ICON_FILE, 15, 1.7);
    cfgIco.classList.add("card-icon");
    cfgTitleGroup.appendChild(cfgIco);
    const cfgTitle = el("h3", "card-title", t("dash.cfg.title"));
    cfgTitleGroup.appendChild(cfgTitle);

    const cfgBusyBadge = el("span", "cfg-busy-badge");
    cfgBusyBadge.style.display = "none";
    cfgBusyBadge.appendChild(el("span", "cfg-spinner"));
    const cfgBusyLabel = el("span", "", t("dash.cfg.busy"));
    cfgBusyBadge.appendChild(cfgBusyLabel);

    cfgHeader.appendChild(cfgTitleGroup);
    cfgHeader.appendChild(cfgBusyBadge);

    const cfgActions = el("div", "dash-btn-row");

    const btnSaveDefault = makeIconButton(
      "btn btn-primary btn-sm",
      t("dash.cfg.save"),
      ICON_SAVE,
      function () {
        sendIpc({ type: "saveJsonDefault" });
      }
    );

    const btnSaveAs = makeIconButton(
      "btn btn-secondary btn-sm",
      t("dash.cfg.saveAs"),
      ICON_SAVE,
      function () {
        sendIpc({ type: "saveJsonAs" });
      }
    );

    const btnSep = el("span", "btn-group-sep");
    btnSep.setAttribute("aria-hidden", "true");

    const btnLoadDefault = makeIconButton(
      "btn btn-secondary btn-sm",
      t("dash.cfg.load"),
      ICON_UPLOAD,
      function () {
        sendIpc({ type: "loadJsonDefault" });
      }
    );

    const btnLoadDialog = makeIconButton(
      "btn btn-secondary btn-sm",
      t("dash.cfg.loadDialog"),
      ICON_FOLDER,
      function () {
        sendIpc({ type: "loadJsonDialog" });
      }
    );

    cfgActions.appendChild(btnSaveDefault);
    cfgActions.appendChild(btnSaveAs);
    cfgActions.appendChild(btnSep);
    cfgActions.appendChild(btnLoadDefault);
    cfgActions.appendChild(btnLoadDialog);

    const cfgFeedback = makeAlert("alert-ok", ICON_WARN);

    const pathWell = el("div", "path-well");
    const pathLabel = el("span", "path-well-label", t("dash.cfg.activePath"));
    const pathValue = el("span", "mono path-well-value", "--");
    pathWell.appendChild(pathLabel);
    pathWell.appendChild(pathValue);

    const cfgMeta = el("div", "dash-meta-row");
    const lastFileWrap = el("div", "dash-meta-item");
    const lastFileLabel = el("span", "dash-meta-label", t("dash.cfg.lastFile"));
    lastFileWrap.appendChild(lastFileLabel);
    const lastFileValue = el("span", "mono", t("dash.cfg.noneSession"));
    lastFileWrap.appendChild(lastFileValue);

    const lastTimeWrap = el("div", "dash-meta-item");
    const lastTimeLabel = el("span", "dash-meta-label", t("dash.cfg.time"));
    lastTimeWrap.appendChild(lastTimeLabel);
    const lastTimeValue = el("span", "mono tabular-nums", "--");
    lastTimeWrap.appendChild(lastTimeValue);

    cfgMeta.appendChild(lastFileWrap);
    cfgMeta.appendChild(lastTimeWrap);

    cfgCard.appendChild(cfgHeader);
    cfgCard.appendChild(cfgActions);
    cfgCard.appendChild(cfgFeedback.root);
    cfgCard.appendChild(pathWell);
    cfgCard.appendChild(cfgMeta);

    wrapper.appendChild(topGrid);
    wrapper.appendChild(sumCard);
    wrapper.appendChild(cfgCard);

    container.appendChild(wrapper);

    refs = {
      connTitle: connTitle,
      reconnectBtn: reconnectBtn,
      framesLabel: framesLabel,
      afkTitle: afkTitle,
      idleLabel: idleBox.label,
      autoAfkLabel: autoAfkBox.label,
      afkFooterLabel: afkFooterLabel,
      afkConfigBtn: afkConfigBtn,
      sumTitle: sumTitle,
      btnOpenLights: btnOpenLights,
      btnAllRainbowLabel: btnAllRainbowLabel,
      previewLabel: previewLabel,
      statKeyStaticLabel: statKeyStatic.label,
      statKeyRainbowLabel: statKeyRainbow.label,
      statBarStaticLabel: statBarStatic.label,
      statBarRainbowLabel: statBarRainbow.label,
      swatchTitle: swatchTitle,
      cfgTitle: cfgTitle,
      cfgBusyLabel: cfgBusyLabel,
      btnSaveDefault: btnSaveDefault,
      btnSaveAs: btnSaveAs,
      btnLoadDefault: btnLoadDefault,
      btnLoadDialog: btnLoadDialog,
      pathLabel: pathLabel,
      lastFileLabel: lastFileLabel,
      lastTimeLabel: lastTimeLabel,
      statusDot: statusDot,
      statusMessage: statusMessage,
      framesValue: framesValue,
      alertsStack: alertsStack,
      errorAlert: errorAlert,
      warningAlert: warningAlert,
      afkBadge: afkBadge,
      idleValue: idleBox.value,
      autoAfkValue: autoAfkBox.value,
      cfgCard: cfgCard,
      cfgBusyBadge: cfgBusyBadge,
      cfgButtons: [btnSaveDefault, btnSaveAs, btnLoadDefault, btnLoadDialog],
      cfgFeedback: cfgFeedback,
      pathValue: pathValue,
      lastFileValue: lastFileValue,
      lastTimeValue: lastTimeValue,
      previewMeta: previewMeta,
      miniKbInner: miniKbInner,
      miniBar: miniBar,
      miniKeys: [],
      miniZones: [],
      layoutSignature: "",
      statKeyStatic: statKeyStatic.value,
      statKeyRainbow: statKeyRainbow.value,
      statBarStatic: statBarStatic.value,
      statBarRainbow: statBarRainbow.value,
      ratioStaticLabel: ratioStaticLabel,
      ratioRainbowLabel: ratioRainbowLabel,
      ratioStaticSeg: ratioStaticSeg,
      ratioRainbowSeg: ratioRainbowSeg,
      swatchList: swatchList,
      swatchSignature: "",
    };

    if (!i18nBound && window.G316X_I18N && typeof window.G316X_I18N.onChange === "function") {
      i18nBound = true;
      window.G316X_I18N.onChange(applyDashboardTranslations);
    }
  }

  function ensureMiniLayout(layout) {
    if (!refs || !layout) return;
    const keys = Array.isArray(layout.keys) ? layout.keys : [];
    const lightBar = Array.isArray(layout.lightBar) ? layout.lightBar : [];
    const gridW = Number(layout.gridWidth) > 0 ? Number(layout.gridWidth) : 21.25;
    const gridH = Number(layout.gridHeight) > 0 ? Number(layout.gridHeight) : 6.25;
    const sig = gridW + "x" + gridH + ":" + keys.length + ":" + lightBar.length;

    if (refs.layoutSignature === sig) return;
    refs.layoutSignature = sig;

    refs.miniKbInner.style.aspectRatio = gridW + " / " + gridH;
    setTextIfChanged(
      refs.previewMeta,
      t("dash.sum.previewMeta", { keys: keys.length, zones: lightBar.length })
    );

    // Build mini keys inside .mini-kb-inner
    refs.miniKbInner.textContent = "";
    refs.miniKeys = [];

    for (let i = 0; i < keys.length; i++) {
      const k = keys[i];
      const rect = Array.isArray(k.uiRect) ? k.uiRect : [0, 0, 1, 1];
      const keyEl = el("div", "mini-key");
      keyEl.style.left = ((rect[0] / gridW) * 100).toFixed(3) + "%";
      keyEl.style.top = ((rect[1] / gridH) * 100).toFixed(3) + "%";
      keyEl.style.width = ((rect[2] / gridW) * 100).toFixed(3) + "%";
      keyEl.style.height = ((rect[3] / gridH) * 100).toFixed(3) + "%";
      keyEl.title = k.name || k.shortLabel || k.id || t("dash.tooltip.keyFallback", { index: i });

      const cap = el("div", "mini-key-cap");
      keyEl.appendChild(cap);
      refs.miniKbInner.appendChild(keyEl);

      const idx = typeof k.index === "number" ? k.index : i;
      refs.miniKeys.push({ index: idx, root: keyEl, cap: cap });
    }

    // Build mini light bar zones strictly sorted by zoneIndex (0..29)
    refs.miniBar.textContent = "";
    refs.miniZones = [];

    const orderedZones = lightBar.slice().sort(function (a, b) {
      const ai = typeof a.zoneIndex === "number" ? a.zoneIndex : 0;
      const bi = typeof b.zoneIndex === "number" ? b.zoneIndex : 0;
      return ai - bi;
    });

    for (let j = 0; j < orderedZones.length; j++) {
      const z = orderedZones[j];
      const zoneEl = el("div", "mini-zone");
      zoneEl.title = z.name || z.id || t("dash.tooltip.zoneFallback", { index: j });
      refs.miniBar.appendChild(zoneEl);

      const zIdx = typeof z.zoneIndex === "number" ? z.zoneIndex : j;
      refs.miniZones.push({ index: zIdx, root: zoneEl });
    }
  }

  function updateSwatches(keyModes, barModes, rainbowTotal) {
    const countsByHex = new Map();

    const tally = function (modes) {
      if (!Array.isArray(modes)) return;
      for (let i = 0; i < modes.length; i++) {
        const m = modes[i];
        if (m && m.type === "static") {
          const hex = rgbToHex(m.r, m.g, m.b).toUpperCase();
          countsByHex.set(hex, (countsByHex.get(hex) || 0) + 1);
        }
      }
    };

    tally(keyModes);
    tally(barModes);

    const sorted = Array.from(countsByHex.entries()).sort(function (a, b) {
      if (b[1] !== a[1]) return b[1] - a[1];
      return a[0].localeCompare(b[0]);
    });

    let sig = "R:" + rainbowTotal;
    for (let i = 0; i < sorted.length; i++) {
      sig += "|" + sorted[i][0] + ":" + sorted[i][1];
    }

    if (refs.swatchSignature === sig) return;
    refs.swatchSignature = sig;

    const list = refs.swatchList;
    list.textContent = "";

    const visibleCount = Math.min(MAX_SWATCHES, sorted.length);
    for (let i = 0; i < visibleCount; i++) {
      const hex = sorted[i][0];
      const count = sorted[i][1];

      const chip = el("div", "swatch-chip");
      const sq = el("span", "swatch-box");
      sq.style.backgroundColor = hex;

      const hexSpan = el("span", "mono", hex);
      const countSpan = el("span", "swatch-count", "×" + count);

      chip.appendChild(sq);
      chip.appendChild(hexSpan);
      chip.appendChild(countSpan);
      list.appendChild(chip);
    }

    const extra = sorted.length - visibleCount;
    if (extra > 0) {
      list.appendChild(
        el("span", "swatch-chip swatch-more", t("dash.sum.more", { count: extra }))
      );
    }

    if (rainbowTotal > 0) {
      const rb = el("div", "swatch-chip swatch-rainbow");
      rb.appendChild(el("span", "swatch-box rainbow-bg"));
      rb.appendChild(el("span", "", t("dash.sum.rainbow")));
      rb.appendChild(el("span", "swatch-count", "×" + rainbowTotal));
      list.appendChild(rb);
    }

    if (sorted.length === 0 && rainbowTotal === 0) {
      list.appendChild(el("span", "swatch-empty", t("dash.sum.emptyPalette")));
    }
  }

  window.G316X.renderDashboard = function (state, layout) {
    const container = document.getElementById("tab-dashboard");
    if (!container || !state) return;

    lastState = state;
    lastLayout = layout || lastLayout;

    if (!refs || !container.contains(refs.statusDot)) {
      buildSkeleton(container);
    }

    ensureMiniLayout(layout);

    // 1. Connection Card
    const conn = state.connection || {};
    const isConnected = Boolean(conn.connected);
    refs.statusDot.classList.toggle("connected", isConnected);
    refs.statusDot.classList.toggle("disconnected", !isConnected);

    setTextIfChanged(
      refs.statusMessage,
      conn.statusMessage || (isConnected ? t("dash.conn.connected") : t("dash.conn.disconnected"))
    );
    setTextIfChanged(refs.framesValue, formatInt(conn.framesSent || 0));

    const hasErr = Boolean(conn.lastError);
    const hasWarn = Boolean(conn.conflictWarning);
    refs.alertsStack.style.display = hasErr || hasWarn ? "" : "none";

    if (hasErr) {
      refs.errorAlert.root.style.display = "";
      setTextIfChanged(refs.errorAlert.text, String(conn.lastError));
    } else {
      refs.errorAlert.root.style.display = "none";
    }

    if (hasWarn) {
      refs.warningAlert.root.style.display = "";
      setTextIfChanged(refs.warningAlert.text, String(conn.conflictWarning));
    } else {
      refs.warningAlert.root.style.display = "none";
    }

    // 2. Activity & AFK Card
    const isAfk = Boolean(conn.isAfk);
    setTextIfChanged(refs.afkBadge, isAfk ? t("header.afkIdle") : t("header.afkActive"));
    refs.afkBadge.classList.toggle("badge-afk", isAfk);
    refs.afkBadge.classList.toggle("badge-active", !isAfk);

    const idleSecs = Math.max(0, Math.floor(Number(conn.idleSecs) || 0));
    setTextIfChanged(refs.idleValue, idleSecs + " s");

    const afkEnabled = Boolean(state.afkEnabled);
    const afkTimeout = Math.max(0, Math.floor(Number(state.afkTimeoutSecs) || 0));
    setTextIfChanged(
      refs.autoAfkValue,
      afkEnabled ? t("dash.afk.enabled", { secs: afkTimeout }) : t("dash.afk.disabled")
    );

    // 3. Config Widget
    const busy = state.fileOpBusy === true;
    refs.cfgCard.classList.toggle("is-busy", busy);
    refs.cfgBusyBadge.style.display = busy ? "" : "none";
    for (let i = 0; i < refs.cfgButtons.length; i++) {
      refs.cfgButtons[i].disabled = busy;
    }

    const fb = state.configFeedback || {};
    setFeedbackAlert(refs.cfgFeedback, fb.lastMessage || "", Boolean(fb.lastIsError));

    setTextIfChanged(refs.pathValue, state.configPath || "--");
    setTextIfChanged(
      refs.lastFileValue,
      fb.lastSavedPath || t("dash.cfg.noneSession")
    );
    setTextIfChanged(refs.lastTimeValue, fb.lastSavedTime || "--");

    // 4. Mini-keyboard & light bar live preview
    const keyModes = Array.isArray(state.keyModes) ? state.keyModes : [];
    const keyColors = Array.isArray(state.keyColors) ? state.keyColors : [];
    for (let i = 0; i < refs.miniKeys.length; i++) {
      const entry = refs.miniKeys[i];
      const idx = entry.index;
      const mode = keyModes[idx];
      const color = keyColors[idx];
      const isRb = isDynamicMode(mode);
      entry.root.classList.toggle("is-rainbow", isRb);
      entry.cap.classList.toggle("is-rainbow", isRb);
      applyLiveColorStyle(entry.cap, color, isRb);
    }

    const barModes = Array.isArray(state.barModes) ? state.barModes : [];
    const barColors = Array.isArray(state.barColors) ? state.barColors : [];
    for (let j = 0; j < refs.miniZones.length; j++) {
      const entry = refs.miniZones[j];
      const idx = entry.index;
      const mode = barModes[idx];
      const color = barColors[idx];
      const isRb = isDynamicMode(mode);
      entry.root.classList.toggle("is-rainbow", isRb);
      applyLiveColorStyle(entry.root, color, isRb);
    }

    // 5. Stat counters & ratio bar
    const keyTally = countModes(keyModes);
    const barTally = countModes(barModes);
    const counts = state.counts || {};
    const keyStatic = keyModes.length > 0
      ? keyTally.staticCount
      : Number(counts.keyStatic) || 0;
    const keyRainbow = keyModes.length > 0
      ? keyTally.rainbowCount
      : Number(counts.keyRainbow) || 0;
    const barStatic = barModes.length > 0
      ? barTally.staticCount
      : Number(counts.barStatic) || 0;
    const barRainbow = barModes.length > 0
      ? barTally.rainbowCount
      : Number(counts.barRainbow) || 0;

    setTextIfChanged(refs.statKeyStatic, String(keyStatic));
    setTextIfChanged(refs.statKeyRainbow, String(keyRainbow));
    setTextIfChanged(refs.statBarStatic, String(barStatic));
    setTextIfChanged(refs.statBarRainbow, String(barRainbow));

    const staticTotal = keyStatic + barStatic;
    const rainbowTotal = keyRainbow + barRainbow;
    const grandTotal = staticTotal + rainbowTotal;
    const staticPct = grandTotal > 0 ? Math.round((staticTotal / grandTotal) * 100) : 0;
    const rainbowPct = grandTotal > 0 ? 100 - staticPct : 0;

    setTextIfChanged(
      refs.ratioStaticLabel,
      t("dash.sum.ratioStatic", { count: staticTotal, pct: staticPct })
    );
    setTextIfChanged(
      refs.ratioRainbowLabel,
      t("dash.sum.ratioRainbow", { count: rainbowTotal, pct: rainbowPct })
    );
    refs.ratioStaticSeg.style.width = staticPct + "%";
    refs.ratioRainbowSeg.style.width = rainbowPct + "%";

    // 6. Distinct configured color palette breakdown
    updateSwatches(keyModes, barModes, rainbowTotal);
  };
})();
