//! Что играет во вкладке и кнопки для островка (`ui/island.js`): название, исполнитель,
//! пауза, «дальше», «назад» и видео внутри островка (`tabs::mini`).
//!
//! Скрипт [`SCRIPT`] встаёт в главный фрейм раньше скриптов страницы и запоминает
//! обработчики кнопок мультимедиа, которые ставит страница
//! (`navigator.mediaSession.setActionHandler`): по ним работают «дальше» и «назад»,
//! как у кнопок на клавиатуре. Сам `setActionHandler` остаётся настоящим и вызывается
//! как есть. Браузер спрашивает страницу через `window.__axiomMedia` без жеста
//! пользователя ([`QUERY`], [`action`]); страница видит эту функцию, но через неё
//! может только нажать свои же кнопки.
//!
//! Видео в островке ([`Action::Peek`], `tabs::mini`): страница выводит своё видео в
//! верхний слой (`popover`) поверх всего, в заданный прямоугольник ([`mini_script`]), на
//! чёрном фоне и со скруглёнными углами. Если верхний слой недоступен, кадры видео
//! рисуются на canvas поверх страницы. На Windows размер вкладки при этом не меняется
//! (сайт не перестраивает страницу), браузер показывает только вырез под чёлкой; на Linux
//! вкладка размером с остров. Само видео остаётся на своём месте в документе и играет
//! дальше; стиль — отдельный лист (`adoptedStyleSheets`), его не блокирует CSP сайта.
//! Переставит сайт плеер (YouTube в узком окне) — браузер снимет видео с верхнего слоя,
//! и скрипт сразу вернёт его туда. Видео проявляется из чёрного, пока
//! остров выезжает, и гаснет, когда уезжает ([`mini_fade`]); браузер сначала ждёт, пока
//! страница его нарисует ([`MINI_PAINTED`]), — иначе на первом кадре мелькнула бы
//! страница, какой её видели в последний раз. [`Action::Unpeek`] возвращает всё как было.
//!
//! Видео и звук во встроенных чужих фреймах (плеер с другого сайта) отсюда не видны:
//! для них островок показывает только вкладку и звук.

use serde::{Deserialize, Serialize};

use crate::tabs::mini::Bezier;

/// Скрипт главного фрейма вкладки (см. описание модуля).
pub const SCRIPT: &str = r#"(() => {
  const W = window;
  const D = document;
  const call = Reflect.apply;
  const quiet = (f) => { try { return f(); } catch {} };
  // Свои, пока страница не подменила: ими островок ждёт, пока видео нарисуется.
  const P = W.Promise;
  const raf = W.requestAnimationFrame.bind(W);
  const later = W.setTimeout.bind(W);
  const handlers = new Map();
  quiet(() => {
    const P = MediaSession.prototype;
    const d = Object.getOwnPropertyDescriptor(P, 'setActionHandler');
    const native = d.value;
    const ms = () => quiet(() => navigator.mediaSession);
    const wrapped = new Proxy(native, {
      apply(target, self, args) {
        quiet(() => {
          if (self !== ms()) return;
          const a = String(args[0]);
          if (typeof args[1] === 'function') handlers.set(a, args[1]); else handlers.delete(a);
        });
        return call(target, self, args);
      },
    });
    Object.defineProperty(P, 'setActionHandler', { ...d, value: wrapped });
  });
  // Последний заигравший элемент, в том числе не в документе (`new Audio()`).
  let last = null;
  quiet(() => W.addEventListener('play', (e) => quiet(() => {
    if (e.target instanceof HTMLMediaElement) last = new WeakRef(e.target);
  }), true));
  const lastEl = () => (last ? last.deref() || null : null);
  const media = () => {
    const list = Array.from(D.querySelectorAll('video,audio'));
    const l = lastEl();
    if (l && !list.includes(l)) list.push(l);
    return list;
  };
  const playing = (m) => !m.paused && !m.ended;
  const area = (m) => (m.tagName === 'VIDEO' ? m.clientWidth * m.clientHeight : 0);
  const pick = () => media().filter(playing).sort((a, b) => area(b) - area(a))[0] || lastEl();
  // Видео, которое стоит показывать в островке: настоящее и не крошечное (не превью и не реклама в углу).
  const big = (m) => !!m && m.tagName === 'VIDEO' && m.videoWidth > 0 && m.clientWidth >= 200
    && m.clientHeight >= 112;

  // Кнопка PiP появляется поверх видео, когда пользователь подводит к нему мышь.
  // Отдельный shadow root защищает оформление от CSS сайта; запрос PiP вызывается
  // непосредственно из click-обработчика, чтобы браузер видел жест пользователя.
  let pipHost = null;
  let pipButton = null;
  let pipTarget = null;
  let pipHideTimer = 0;
  let pipFrame = 0;
  let pipX = 0;
  let pipY = 0;
  function makePipButton() {
    if (pipHost) return;
    const host = D.createElement('div');
    host.style.cssText = 'position:fixed;inset:0;width:100%;height:100%;z-index:2147483647;pointer-events:none;isolation:isolate;';
    const shadow = host.attachShadow({ mode: 'closed' });
    const style = D.createElement('style');
    style.textContent = `
      button{position:absolute;z-index:1;display:flex;align-items:center;gap:7px;left:0;top:0;transform:translate(-50%,0);padding:8px 13px;border:1px solid rgba(255,255,255,.2);border-radius:999px;background:rgba(20,20,24,.9);color:#fff;box-shadow:0 3px 18px rgba(0,0,0,.35);font:600 12px/1.2 system-ui,Segoe UI,sans-serif;white-space:nowrap;cursor:pointer;opacity:0;visibility:hidden;pointer-events:none;transition:opacity .14s ease,transform .14s ease;backdrop-filter:blur(12px);-webkit-backdrop-filter:blur(12px)}
      button.show{opacity:1;visibility:visible;pointer-events:auto;transform:translate(-50%,0)}
      button:hover{background:rgba(43,43,51,.96);border-color:rgba(255,255,255,.36)}
      button:active{transform:translate(-50%,1px) scale(.97)}
      svg{width:16px;height:16px;flex:none;fill:none;stroke:currentColor;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
    `;
    const button = D.createElement('button');
    button.type = 'button';
    button.setAttribute('aria-label', 'Открыть видео в плавающем окне');
    button.title = 'Картинка в картинке';
    button.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2.5"/><path d="M13 12h6v5h-6z"/><path d="M6 8h5"/></svg><span>Открыть в окне</span>';
    button.addEventListener('pointerenter', () => clearTimeout(pipHideTimer));
    button.addEventListener('pointerleave', schedulePipHide);
    button.addEventListener('click', (event) => {
      event.preventDefault();
      event.stopPropagation();
      const video = pipTarget;
      if (video && video.isConnected && big(video)) {
        const result = quiet(() => {
          if (typeof video.requestPictureInPicture === 'function') {
            return video.requestPictureInPicture();
          }
          if (typeof video.webkitSetPresentationMode === 'function') {
            video.webkitSetPresentationMode('picture-in-picture');
            return null;
          }
          return null;
        });
        if (result && typeof result.catch === 'function') result.catch(() => {});
      }
      hidePipButton();
    });
    shadow.append(style, button);
    D.documentElement.append(host);
    pipHost = host;
    pipButton = button;
  }
  function positionPipButton(video) {
    if (!pipButton || !video?.isConnected) return;
    const rect = video.getBoundingClientRect();
    const x = Math.max(72, Math.min(W.innerWidth - 72, rect.left + rect.width / 2));
    const y = Math.max(8, rect.top + 8); // Верхняя центральная позиция прямо поверх видео.
    pipButton.style.left = `${Math.round(x)}px`;
    pipButton.style.top = `${Math.round(y)}px`;
  }
  function showPipButton(video) {
    if (D.pictureInPictureElement || !big(video) || video.hasAttribute(MARK)) return;
    makePipButton();
    if (!pipButton) return;
    clearTimeout(pipHideTimer);
    pipTarget = video;
    positionPipButton(video);
    pipButton.classList.add('show');
  }
  function hidePipButton() {
    clearTimeout(pipHideTimer);
    pipTarget = null;
    pipButton?.classList.remove('show');
  }
  function schedulePipHide() {
    clearTimeout(pipHideTimer);
    pipHideTimer = later(hidePipButton, 180);
  }
  function videoAt(x, y) {
    // YouTube and many other players put their own controls/overlays above <video>,
    // so elementsFromPoint() often returns a DIV instead of the actual video.
    // Use visible video rectangles and a small hover margin instead.
    const videos = quiet(() => Array.from(D.querySelectorAll('video'))) || [];
    const candidates = [];
    for (const video of videos) {
      if (!big(video) || video.hasAttribute(MARK)) continue;
      const rect = quiet(() => video.getBoundingClientRect());
      if (!rect || rect.width < 200 || rect.height < 112) continue;
      const style = quiet(() => W.getComputedStyle(video));
      if (style && (style.display === 'none' || style.visibility === 'hidden' || Number(style.opacity) === 0)) continue;
      const margin = 14;
      if (x < rect.left - margin || x > rect.right + margin
          || y < rect.top - margin || y > rect.bottom + margin) continue;
      candidates.push({ video, area: rect.width * rect.height });
    }
    candidates.sort((a, b) => b.area - a.area);
    return candidates[0]?.video || null;
  }
  D.addEventListener('pointermove', (event) => {
    if (event.pointerType === 'touch') return;
    if (pipHost && event.composedPath().includes(pipHost)) { clearTimeout(pipHideTimer); return; }
    pipX = event.clientX;
    pipY = event.clientY;
    if (pipFrame) return;
    pipFrame = raf(() => {
      pipFrame = 0;
      if (D.pictureInPictureElement) { schedulePipHide(); return; }
      const video = videoAt(pipX, pipY);
      if (video) showPipButton(video); else if (pipTarget) schedulePipHide();
    });
  }, true);
  D.addEventListener('pointerleave', schedulePipHide, true);
  W.addEventListener('blur', hidePipButton);
  W.addEventListener('resize', () => { if (pipTarget) positionPipButton(pipTarget); });
  W.addEventListener('scroll', () => { if (pipTarget) positionPipButton(pipTarget); }, true);
  D.addEventListener('enterpictureinpicture', hidePipButton, true);

  const press = (name) => {
    const h = handlers.get(name);
    if (!h) return false;
    quiet(() => h({ action: name }));
    return true;
  };
  // ---------- видео в островке: поверх всего на чёрном, в заданном месте ----------
  const MARK = 'data-axiom-mini';
  const hasPopover = typeof W.HTMLElement.prototype.showPopover === 'function';
  let sheet = null;
  let place = ''; // где видео: правила из последнего mini()
  let preview = null;
  let previewWidth = 0;
  let previewHeight = 0;
  let hasFrame = false;
  // Проявление и угасание видео — в такт острову: длительность (мс) и кривая от браузера.
  let fadeIn = 'opacity 0ms,scale 0ms';
  let fadeOut = 'opacity 0ms,scale 0ms';
  let shownEl = null;
  let keep = null; // следит, чтобы видео не выпало из верхнего слоя, пока оно в островке
  const ours = new WeakSet(); // popover поставили мы, а не страница
  const num = (v) => (typeof v === 'number' && isFinite(v) ? Math.round(v) : null);
  function size() {
    const v = pick();
    return big(v) ? { w: v.videoWidth, h: v.videoHeight } : null;
  }
  // Прямоугольник — в логических px окна; `s` — масштаб экрана. У страницы ещё свой
  // масштаб (Ctrl+колесо): CSS px = логические / (devicePixelRatio / s).
  function mini(x, y, w, h, s) {
    const z = s > 0 ? W.devicePixelRatio / s : 1;
    [x, y, w, h] = [x, y, w, h].map((v) => num(v / (z > 0 ? z : 1)));
    if (x == null || y == null || !(w > 0) || !(h > 0)) return false;
    const shown = shownEl ? shownEl.deref() : null;
    const v = shown && shown.isConnected ? shown : pick();
    // Уже показанное видео стоит размером с остров (и вкладка на Linux тоже) — оно
    // меньше «видео для островка», но переставлять его можно.
    if (!v || (v !== shown && !big(v))) return false;
    shownEl = new WeakRef(v);
    // Рамка — ровно по кадру видео, посередине острова: иначе object-fit:contain
    // оставляет внутри неё чёрные поля, скругление достаётся полям, а у самой
    // картинки углы острые (видео 21:9 или 4:3 в острове 16:9, вертикальные ролики).
    const vw = v.videoWidth;
    const vh = v.videoHeight;
    if (vw > 0 && vh > 0) {
      const ratio = vw / vh;
      let fw = w;
      let fh = Math.round(w / ratio);
      if (fh > h) { fh = h; fw = Math.round(h * ratio); }
      if (fw > 0 && fh > 0) {
        x += Math.round((w - fw) / 2);
        y += Math.round((h - fh) / 2);
        w = fw;
        h = fh;
      }
    }
    previewWidth = w;
    previewHeight = h;
    place = `left:${x}px!important;top:${y}px!important;width:${w}px!important;height:${h}px!important`;
    restyle();
    if (preview || !hasPopover) return startPreview();
    // Впервые — видео ещё не видно (на чёрном фоне): проявится, когда остров тронется
    // ('miniin'); дальше только двигаем.
    if (!v.hasAttribute(MARK)) v.setAttribute(MARK, 'pre');
    if (!v.hasAttribute('popover')) { ours.add(v); v.setAttribute('popover', 'manual'); }
    if (!v.matches(':popover-open')) quiet(() => v.showPopover());
    // Сайт может переставить плеер в другое место страницы: YouTube так делает, когда
    // окно сужается (на Linux вкладка под чёлкой размером с остров). Убранный из
    // документа popover браузер закрывает молча, видео возвращается на страницу, и в
    // острове виден сайт. Поэтому, пока видео в островке, возвращаем его в верхний
    // слой после каждой перестановки — раньше, чем кадр нарисуется.
    if (!keep) {
      keep = new MutationObserver(() => quiet(relift));
      keep.observe(D.documentElement, { childList: true, subtree: true });
    }
    return v.matches(':popover-open');
  }
  // Canvas показывает кадры того же плеера, не перемещая его в документе.
  function startPreview() {
    if (preview) return true;
    const canvas = D.createElement('canvas');
    const ctx = canvas.getContext('2d', { alpha: false });
    if (!ctx) return false;
    if (keep) { keep.disconnect(); keep = null; }
    const original = shownEl?.deref();
    if (original?.hasAttribute(MARK)) drop(original);
    canvas.setAttribute(MARK, 'pre');
    canvas.addEventListener('click', () => act('toggle', []));
    D.documentElement.appendChild(canvas);
    preview = canvas;
    let lastTime = -1;
    let lastVideo = null;
    const draw = () => {
      if (preview !== canvas) return;
      const current = shownEl?.deref();
      const video = current?.isConnected ? current : pick();
      if (video?.tagName === 'VIDEO' && video.isConnected && video.readyState >= 2
          && video.videoWidth > 0 && video.videoHeight > 0) {
        const ratio = Math.min(1, previewWidth * W.devicePixelRatio / video.videoWidth,
          previewHeight * W.devicePixelRatio / video.videoHeight);
        const width = Math.max(1, Math.round(video.videoWidth * ratio));
        const height = Math.max(1, Math.round(video.videoHeight * ratio));
        if (video !== lastVideo || video.currentTime !== lastTime
            || canvas.width !== width || canvas.height !== height) {
          if (canvas.width !== width) canvas.width = width;
          if (canvas.height !== height) canvas.height = height;
          quiet(() => {
            ctx.drawImage(video, 0, 0, width, height);
            hasFrame = true;
            lastVideo = video;
            lastTime = video.currentTime;
          });
        }
      }
      raf(draw);
    };
    draw();
    return true;
  }
  function relift() {
    let v = shownEl ? shownEl.deref() : null;
    if (!v) return;
    if (!v.isConnected) {
      // Плеер заменил само видео — в остров новое, если оно играет (в том же виде).
      const n = pick();
      if (!n || n === v || n.tagName !== 'VIDEO' || !n.isConnected || !playing(n)) return;
      const state = v.getAttribute(MARK) || 'in';
      drop(v);
      n.setAttribute(MARK, state);
      if (!n.hasAttribute('popover')) { ours.add(n); n.setAttribute('popover', 'manual'); }
      v = n;
      shownEl = new WeakRef(v);
    }
    if (!v.matches(':popover-open')) quiet(() => v.showPopover());
  }
  function drop(v) {
    quiet(() => v.hidePopover());
    v.removeAttribute(MARK);
    if (ours.has(v)) { ours.delete(v); v.removeAttribute('popover'); }
  }
  // Видео — в остров, поверх всего на чёрном. Пока остров не тронулся ('pre') — его не
  // видно; выезжает ('in') — проявляется и чуть подрастает от верха, как из чёлки; уезжает
  // ('out') — гаснет. Переходы, а не анимации: вернули мышь посреди угасания — видео
  // снова проявляется с той же яркости, без вспышки.
  function restyle() {
    if (!sheet) sheet = new CSSStyleSheet();
    const target = `:is(video,canvas)[${MARK}`;
    sheet.replaceSync(`${target}]{position:fixed!important;${place};right:auto!important;bottom:auto!important;max-width:none!important;max-height:none!important;min-width:0!important;min-height:0!important;margin:0!important;padding:0!important;border:0!important;border-radius:14px!important;object-fit:contain!important;background:#000!important;transform:none!important;transform-origin:50% 0!important;visibility:visible!important;clip-path:inset(0 round 14px)!important;filter:none!important;z-index:2147483647!important;overflow:hidden!important;animation:none!important}${target}="pre"]{opacity:0!important;scale:.94!important;transition:none!important}${target}="in"]{opacity:1!important;scale:1!important;transition:${fadeIn}!important}${target}="out"]{opacity:0!important;scale:.97!important;transition:${fadeOut}!important}video[${MARK}]::backdrop{background:#000!important}`);
    quiet(() => { if (!D.adoptedStyleSheets.includes(sheet)) D.adoptedStyleSheets = [...D.adoptedStyleSheets, sheet]; });
  }
  // Переход длиной `ms` по кривой `ease` (только цифры, точки и запятые).
  const fade = (ms, ease) => {
    const d = `${Math.max(0, Math.round(+ms || 0))}ms`;
    const e = /^[\d.,]+$/.test(String(ease)) ? `cubic-bezier(${ease})` : 'ease';
    return `opacity ${d} ${e},scale ${d} ${e}`;
  };
  function unmini() {
    if (keep) { keep.disconnect(); keep = null; }
    if (preview) { preview.remove(); preview = null; }
    hasFrame = false;
    const v = shownEl ? shownEl.deref() : null;
    shownEl = null;
    if (v?.hasAttribute(MARK)) drop(v);
    quiet(() => { D.adoptedStyleSheets = D.adoptedStyleSheets.filter((s) => s !== sheet); });
    return true;
  }
  function info() {
    const ms = quiet(() => navigator.mediaSession);
    const md = ms && ms.metadata;
    const el = pick();
    let art = '';
    quiet(() => { for (const a of md.artwork) { const s = String(a.src); if (s.startsWith('https://')) art = s; } });
    return {
      title: md ? String(md.title || '') : '',
      artist: md ? String(md.artist || '') : '',
      art,
      playing: el ? !el.paused : !!ms && ms.playbackState === 'playing',
      toggle: !!el || handlers.has('play') || handlers.has('pause'),
      next: handlers.has('nexttrack'),
      prev: handlers.has('previoustrack'),
      video: big(el),
      muted: el ? !!el.muted : false,
      pip: !!D.pictureInPictureElement,
    };
  }
  function act(a, args) {
    if (a === 'next') return press('nexttrack');
    if (a === 'prev') return press('previoustrack');
    if (a === 'toggle') {
      const on = media().filter(playing);
      if (on.length) {
        if (!press('pause')) for (const m of on) quiet(() => m.pause());
        return true;
      }
      if (press('play')) return true;
      const m = lastEl() || media()[0];
      if (m) quiet(() => m.play().catch(() => {}));
      return !!m;
    }
    if (a === 'size') return size();
    // Видео в обычное окошко «картинка в картинке» (его можно таскать и закрыть).
    if (a === 'pip') {
      unmini();
      const v = pick();
      if (!big(v)) return false;
      quiet(() => v.requestPictureInPicture().catch(() => {}));
      return true;
    }
    if (a === 'unpip') {
      if (D.pictureInPictureElement) quiet(() => D.exitPictureInPicture().catch(() => {}));
      return true;
    }
    if (a === 'mini') return mini(...args);
    if (a === 'unmini') return unmini();
    // Остров уезжает — видео гаснет; вернули мышь — снова проявляется.
    if (a === 'miniout' || a === 'miniin') {
      const v = preview || shownEl?.deref();
      if (!v) return false;
      if (a === 'miniin') fadeIn = fade(...args); else fadeOut = fade(...args);
      restyle();
      v.setAttribute(MARK, a === 'miniout' ? 'out' : 'in');
      return true;
    }
    // Проверяем само видео: два кадра страницы ещё не означают, что плеер в верхнем слое.
    if (a === 'painted') return new P((ok) => {
      // Первая попытка была в скрытой вкладке. Повторяем, когда WebView уже показан.
      if (!preview) {
        quiet(relift);
        const v = shownEl?.deref();
        if (v && quiet(() => v.matches(':popover-open')) !== true) quiet(startPreview);
      }
      // Только что показанная вкладка на слабой машине рисует первые кадры не сразу.
      later(() => ok(false), 500);
      raf(() => raf(() => {
        if (preview) {
          ok(preview.isConnected && hasFrame && D.adoptedStyleSheets.includes(sheet));
          return;
        }
        const v = shownEl ? shownEl.deref() : null;
        ok(quiet(() => !!v && v.isConnected && v.hasAttribute(MARK)
          && v.matches(':popover-open') && D.adoptedStyleSheets.includes(sheet)) === true);
      }));
    });
    return false;
  }
  Object.defineProperty(W, '__axiomMedia', { value: (a, ...args) => quiet(() => (a ? act(String(a), args) : info())) ?? null });
})();"#;

/// Скрипт для вкладок: на всех платформах (на Linux тоже: что играет, кнопки и видео
/// внутри островка, см. `tabs::mini`).
/// PiP-кнопка для встроенных плееров в iframe (включая cross-origin).
/// Wry/WebView2 выполняет этот скрипт во всех фреймах; главный фрейм сразу выходит,
/// чтобы не дублировать основную кнопку из [`SCRIPT`].
pub const FRAME_PIP_SCRIPT: &str = r#"(() => {
  const W = window, D = document;
  // Этот скрипт нужен только внутри iframe: главный документ обслуживает SCRIPT.
  if (W === W.top) return;
  const quiet = (f) => { try { return f(); } catch {} };
  let host = null, button = null, target = null, hideTimer = 0, frame = 0, px = 0, py = 0;
  const later = W.setTimeout.bind(W), raf = W.requestAnimationFrame.bind(W);
  function hide() {
    clearTimeout(hideTimer);
    target = null;
    if (button) button.classList.remove('show');
  }
  function scheduleHide() {
    clearTimeout(hideTimer);
    hideTimer = later(hide, 240);
  }
  function ensure() {
    if (host || !D.documentElement) return;
    host = D.createElement('div');
    host.setAttribute('data-lisa-pip-overlay', '');
    host.style.cssText = 'position:fixed;inset:0;width:100%;height:100%;z-index:2147483647;pointer-events:none;isolation:isolate;';
    const shadow = host.attachShadow({ mode: 'closed' });
    const style = D.createElement('style');
    style.textContent = `
      button{position:absolute;z-index:1;display:flex;align-items:center;gap:7px;left:0;top:0;transform:translate(-50%,0);padding:8px 13px;border:1px solid rgba(255,255,255,.2);border-radius:999px;background:rgba(20,20,24,.94);color:#fff;box-shadow:0 3px 18px rgba(0,0,0,.48);font:600 12px/1.2 system-ui,Segoe UI,sans-serif;white-space:nowrap;cursor:pointer;opacity:0;visibility:hidden;pointer-events:none;transition:opacity .14s ease;backdrop-filter:blur(12px);-webkit-backdrop-filter:blur(12px)}
      button.show{opacity:1;visibility:visible;pointer-events:auto}
      button:hover{background:rgba(43,43,51,.98);border-color:rgba(255,255,255,.4)}
      button:active{transform:translate(-50%,1px) scale(.98)}
      svg{width:16px;height:16px;flex:none;fill:none;stroke:currentColor;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
    `;
    button = D.createElement('button');
    button.type = 'button';
    button.title = 'Открыть видео в плавающем окне';
    button.setAttribute('aria-label', 'Открыть видео в плавающем окне');
    button.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2.5"/><path d="M13 12h6v5h-6z"/><path d="M6 8h5"/></svg><span>Открыть в окне</span>';
    button.addEventListener('pointerenter', () => clearTimeout(hideTimer));
    button.addEventListener('pointerleave', scheduleHide);
    button.addEventListener('click', (event) => {
      event.preventDefault();
      event.stopPropagation();
      const video = target;
      if (video && video.isConnected) {
        // Вызов остаётся непосредственно внутри клика — WebView2 требует user gesture.
        const result = quiet(() => {
          if (typeof video.requestPictureInPicture === 'function') return video.requestPictureInPicture();
          if (typeof video.webkitSetPresentationMode === 'function') {
            video.webkitSetPresentationMode('picture-in-picture');
            return null;
          }
          throw new Error('PiP API недоступен для этого плеера');
        });
        if (result && typeof result.catch === 'function') result.catch(() => {});
      }
      hide();
    });
    shadow.append(style, button);
    D.documentElement.append(host);
  }
  function videoAt(x, y) {
    // Элементы управления плеера часто лежат поверх <video>; проверяем видимые
    // прямоугольники всех видео, а не event.target.
    const videos = quiet(() => Array.from(D.querySelectorAll('video'))) || [];
    let best = null, bestArea = 0;
    for (const video of videos) {
      if (!video.isConnected || video.videoWidth <= 0) continue;
      const rect = quiet(() => video.getBoundingClientRect());
      if (!rect || rect.width < 120 || rect.height < 68) continue;
      const style = quiet(() => W.getComputedStyle(video));
      if (style && (style.display === 'none' || style.visibility === 'hidden' || Number(style.opacity) === 0)) continue;
      const margin = 16;
      if (x < rect.left - margin || x > rect.right + margin || y < rect.top - margin || y > rect.bottom + margin) continue;
      const area = rect.width * rect.height;
      if (area > bestArea) { best = video; bestArea = area; }
    }
    return best;
  }
  function show(video) {
    ensure();
    if (!button) return;
    clearTimeout(hideTimer);
    target = video;
    const rect = video.getBoundingClientRect();
    // Кнопка ровно по центру верхней кромки видео.
    button.style.left = `${Math.round(rect.left + rect.width / 2)}px`;
    button.style.top = `${Math.round(Math.max(4, rect.top + 8))}px`;
    button.classList.add('show');
  }
  function trackPointer(event) {
    if (event.pointerType === 'touch') return;
    if (host && event.composedPath && event.composedPath().includes(host)) {
      clearTimeout(hideTimer);
      return;
    }
    px = event.clientX;
    py = event.clientY;
    if (frame) return;
    frame = raf(() => {
      frame = 0;
      const video = videoAt(px, py);
      if (video) show(video); else if (target) scheduleHide();
    });
  }
  // Слушаем на window в capture-фазе: некоторые iframe-плееры перехватывают события
  // на собственных слоях, и обработчик на document может их не получить.
  W.addEventListener('pointermove', trackPointer, true);
  W.addEventListener('mousemove', trackPointer, true);
  W.addEventListener('pointerleave', scheduleHide, true);
  W.addEventListener('blur', hide);
  W.addEventListener('resize', () => { if (target) show(target); });
  W.addEventListener('scroll', () => { if (target) show(target); }, true);
})();"#;

pub const PAGE_SCRIPT: &str = SCRIPT;

/// Спросить страницу, что играет (ответ — [`Info::parse`]).
pub const QUERY: &str =
    "typeof window.__axiomMedia === 'function' ? window.__axiomMedia('') : null";

/// Кнопка островка.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    /// Пауза или «играть».
    Toggle,
    Next,
    Prev,
    /// Навели мышь на чёлку: видео — в островок под ней (`tabs::mini`). Браузер сначала
    /// спрашивает размер видео (`size`: `{"w":…,"h":…}` или `null`), потом ставит его
    /// ([`mini_script`]).
    Peek,
    /// Убрать видео из островка: страница снова как была, видео играет дальше.
    Unpeek,
    /// Видео — в обычное окошко «картинка в картинке» (только по клику: `run_as_click`).
    Pip,
    /// Закрыть окошко «картинка в картинке», видео играет дальше во вкладке.
    Unpip,
}

impl Action {
    fn name(self) -> &'static str {
        match self {
            Self::Toggle => "toggle",
            Self::Next => "next",
            Self::Prev => "prev",
            Self::Peek => "size",
            Self::Unpeek => "unmini",
            Self::Pip => "pip",
            Self::Unpip => "unpip",
        }
    }
}

/// Скрипт кнопки.
pub fn action(a: Action) -> String {
    format!(
        "typeof window.__axiomMedia === 'function' && window.__axiomMedia('{}')",
        a.name()
    )
}

/// Остров выезжает (`true`: видео проявляется) или уезжает (`false`: гаснет) за `ms`
/// миллисекунд по кривой `curve` — в такт ему.
pub fn mini_fade(on: bool, ms: f64, curve: Bezier) -> String {
    let Bezier(x1, y1, x2, y2) = curve;
    format!(
        "typeof window.__axiomMedia === 'function' && window.__axiomMedia('{}', {}, '{},{},{},{}')",
        if on { "miniin" } else { "miniout" },
        ms.max(0.0).round(),
        x1,
        y1,
        x2,
        y2
    )
}

/// Проверить через два кадра, что видео в верхнем слое. Нет кадров 500 мс — `false`.
/// Для [`crate::tabs::script::ask_after`].
pub const MINI_PAINTED: &str =
    "typeof window.__axiomMedia === 'function' ? window.__axiomMedia('painted') : false";

/// Вывести видео поверх страницы в прямоугольник `x, y, w, h` (логические px окна от
/// верха вкладки; `scale` — масштаб экрана, свой масштаб страницы она учтёт сама).
/// Ответ — `true`, если видео в верхнем слое. Повторный вызов только двигает его.
pub fn mini_script(x: f64, y: f64, w: f64, h: f64, scale: f64) -> String {
    format!(
        "typeof window.__axiomMedia === 'function' && window.__axiomMedia('mini', {}, {}, {}, {}, {})",
        x.round(),
        y.round(),
        w.round(),
        h.round(),
        if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        }
    )
}

const MAX_TEXT: usize = 300;
const MAX_URL: usize = 2048;

/// Ответ страницы. Всё, что пришло от неё, укорочено и без управляющих символов;
/// интерфейс всё равно показывает это только как текст.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Info {
    pub title: String,
    pub artist: String,
    /// Обложка — только `https://`.
    pub art: String,
    pub playing: bool,
    /// Есть ли что ставить на паузу.
    pub toggle: bool,
    pub next: bool,
    pub prev: bool,
    /// Найдено видео подходящего размера.
    pub video: bool,
    /// У самого видео выключен звук (немой автозапуск, превью) — это не «смотрю видео».
    pub muted: bool,
    /// Видео сейчас в окошке «картинка в картинке».
    pub pip: bool,
}

impl Info {
    /// `None` — страница не ответила (нет скрипта, ушла, ошибка).
    pub fn parse(raw: &str) -> Option<Self> {
        let mut info: Self = serde_json::from_str(raw).ok()?;
        info.title = clean(&info.title, MAX_TEXT);
        info.artist = clean(&info.artist, MAX_TEXT);
        if !info.art.starts_with("https://")
            || info.art.len() > MAX_URL
            || info.art.chars().any(char::is_control)
        {
            info.art.clear();
        }
        Some(info)
    }
}

fn clean(s: &str, max: usize) -> String {
    let s: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max)
        .collect();
    s.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_an_answer() {
        let raw = r#"{"title":"Песня","artist":"Группа","art":"https://i.ytimg.com/a.jpg","playing":true,"toggle":true,"next":true,"prev":false,"video":true}"#;
        let info = Info::parse(raw);
        assert!(info.is_some());
        let info = info.unwrap_or_default();
        assert_eq!(info.title, "Песня");
        assert_eq!(info.artist, "Группа");
        assert_eq!(info.art, "https://i.ytimg.com/a.jpg");
        assert!(info.playing && info.toggle && info.next && !info.prev && info.video);
    }

    #[test]
    fn no_answer_is_none() {
        assert_eq!(Info::parse(""), None);
        assert_eq!(Info::parse("null"), None);
        assert_eq!(Info::parse("true"), None);
    }

    #[test]
    fn cleans_page_text() {
        let long = "я".repeat(1000);
        let raw =
            format!(r#"{{"title":"{long}","artist":"a\nb\u0007","art":"javascript:alert(1)"}}"#);
        let info = Info::parse(&raw);
        assert!(info.is_some());
        let info = info.unwrap_or_default();
        assert_eq!(info.title.chars().count(), MAX_TEXT);
        assert_eq!(info.artist, "a b");
        assert!(info.art.is_empty());
        let http = Info::parse(r#"{"art":"http://x/a.jpg"}"#);
        assert_eq!(http.map(|i| i.art.is_empty()), Some(true));
    }

    #[test]
    fn pip_button_is_injected_into_embedded_player_frames() {
        assert!(FRAME_PIP_SCRIPT.contains("if (W === W.top) return;"));
        assert!(FRAME_PIP_SCRIPT.contains("querySelectorAll('video')"));
        assert!(FRAME_PIP_SCRIPT.contains("getBoundingClientRect()"));
        assert!(FRAME_PIP_SCRIPT.contains("requestPictureInPicture"));
        assert!(FRAME_PIP_SCRIPT.contains("data-lisa-pip-overlay"));
        assert!(FRAME_PIP_SCRIPT.contains("W.addEventListener('pointermove'"));
        assert!(FRAME_PIP_SCRIPT.contains("Открыть в окне"));
        assert!(SCRIPT.contains("function showPipButton"));
    }

    #[test]
    fn actions() {
        assert_eq!(
            action(Action::Next),
            "typeof window.__axiomMedia === 'function' && window.__axiomMedia('next')"
        );
        assert_eq!(
            action(Action::Peek),
            "typeof window.__axiomMedia === 'function' && window.__axiomMedia('size')"
        );
        assert_eq!(
            serde_json::from_str::<Action>(r#""unpeek""#).ok(),
            Some(Action::Unpeek)
        );
        assert_eq!(
            mini_script(8.4, 30.0, 384.0, 216.6, 1.25),
            "typeof window.__axiomMedia === 'function' && window.__axiomMedia('mini', 8, 30, 384, 217, 1.25)"
        );
        assert!(serde_json::from_str::<Action>(r#""eval""#).is_err());
        assert_eq!(
            mini_fade(false, 210.4, Bezier(0.4, 0.0, 0.2, 1.0)),
            "typeof window.__axiomMedia === 'function' && window.__axiomMedia('miniout', 210, '0.4,0,0.2,1')"
        );
        assert!(
            mini_fade(true, 460.0, Bezier(0.3, 0.3, 0.0, 1.0))
                .ends_with("('miniin', 460, '0.3,0.3,0,1')")
        );
        assert_eq!(
            serde_json::from_str::<Action>(r#""pip""#).ok(),
            Some(Action::Pip)
        );
    }
}
