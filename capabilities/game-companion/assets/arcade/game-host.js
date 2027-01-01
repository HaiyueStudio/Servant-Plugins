function deviceMediaMatches(query, width, height, fallback) {
    return query.split(',').some(clause => {
        let matched = true, handled = false;
        const rest = clause.replace(/\(\s*(min|max)-(width|height)\s*:\s*([\d.]+)px\s*\)|\(\s*(pointer|any-pointer|hover|any-hover|orientation)\s*:\s*([a-z-]+)\s*\)/g, (_match, bound, axis, limit, feature, value) => {
            handled = true;
            if (bound) {
                const size = axis === 'width' ? width : height;
                matched &&= bound === 'min' ? size >= Number(limit) : size <= Number(limit);
            }
            else
                matched &&= feature === 'orientation' ? value === (width > height ? 'landscape' : 'portrait') : feature.includes('pointer') ? value === 'coarse' : value === 'none';
            return '';
        }).replace(/\b(?:screen|all|and)\b/g, '').trim();
        return handled ? matched && (!rest || fallback(rest)) : fallback(clause);
    });
}
function gameStyles(css, base, touch = false) {
    return css.replace(/@media\s*([^{}]+)\{/g, (match, condition) => {
        if (/prefers-/.test(condition))
            return match;
        let query = condition;
        if (touch)
            query = query.replace(/\(\s*(?:any-)?(?:pointer|hover)\s*:\s*[a-z-]+\s*\)/g, clause => `(${deviceMediaMatches(clause, 1, 1, () => false) ? 'min-width:0px' : 'width:0px'})`);
        if (query !== condition || /(?:min|max)-(?:width|height)|orientation/.test(query))
            return `@container game-viewport ${query.replace(/\b(?:screen|all)\s*(?:and)?/g, '')} {`;
        return match;
    }).replace(/url\(\s*(['"]?)([^'"\s)]+)\1\s*\)/g, (_match, _quote, path) => `url("${new URL(path, base).href}")`)
        .replace(/(?<![\w.#/-])(?:html|body)\b|:root/g, '#game-document')
        .replace(/([\d.]+)(?:dvh|vh)\b/g, (_match, value) => `calc(var(--game-height) * ${Number(value) / 100})`)
        .replace(/([\d.]+)vw\b/g, (_match, value) => `calc(var(--game-width) * ${Number(value) / 100})`)
        .replace(/position:\s*fixed/g, 'position:absolute');
}

function isGameCancellation(error, depth = 0) {
    if (!error || typeof error !== 'object' || depth > 3)
        return false;
    const value = error;
    return value.name === 'AbortError' || value.code === 'E_ENGINE_DESTROYED' || value.code === 'E_ENGINE_INVALID_STATE' && value.context?.state === 'destroyed' || isGameCancellation(value.cause, depth + 1);
}

function canPresentGame(engine, rendered, boots, resources, statuses = []) {
    return engine?.state === 'ready' && (rendered || engine.runningForHost === false) && boots === 0 && resources === 0 && !statuses.some(status => ['starting', 'pending', 'loading', 'initializing'].includes(status ?? ''));
}

function resizeGameViewport(options, width, height) {
    if (!Number.isFinite(width) || !Number.isFinite(height) || width < 1 || height < 1)
        throw new RangeError('Game dimensions must be positive finite numbers.');
    if (options.width === width && options.height === height)
        return false;
    options.width = width;
    options.height = height;
    options.root.style.width = width + 'px';
    options.root.style.height = height + 'px';
    return true;
}

class GameAudio {
    level = 1;
    disposed = false;
    outputs = new Map();
    lifetime = new AbortController();
    attach(context, destination) {
        if (this.disposed)
            throw new DOMException('Game audio has been disposed.', 'AbortError');
        const output = context.createGain();
        output.gain.value = this.level;
        output.connect(destination);
        this.outputs.set(context, output);
        context.addEventListener('statechange', () => { if (context.state === 'closed') {
            output.disconnect();
            this.outputs.delete(context);
        } }, { signal: this.lifetime.signal });
        return output;
    }
    setVolume(level) {
        if (this.disposed)
            return;
        if (!Number.isFinite(level))
            throw new RangeError('Game volume must be finite.');
        const next = Math.max(0, Math.min(1, level));
        if (this.level === next)
            return;
        this.level = next;
        for (const [context, output] of this.outputs) {
            if (context.state === 'closed')
                continue;
            output.gain.cancelScheduledValues(context.currentTime);
            output.gain.setValueAtTime(output.gain.value, context.currentTime);
            output.gain.linearRampToValueAtTime(this.level, context.currentTime + .025);
        }
    }
    snapshot() { return { level: this.level, contexts: this.outputs.size, gains: [...this.outputs.values()].map(output => output.gain.value) }; }
    destroy() { if (this.disposed)
        return; this.disposed = true; this.lifetime.abort(); for (const output of this.outputs.values())
        output.disconnect(); this.outputs.clear(); }
}

class GameScope {
    options;
    body;
    tree;
    moduleUrl;
    pageUrl;
    controller = new AbortController();
    debug = {};
    cleanups = [];
    bridge;
    environment;
    ready;
    audio = new GameAudio();
    engine = null;
    disposed = false;
    frames = new Set();
    timers = new Set();
    intervals = new Set();
    pageHide = new Set();
    viewport = new Set();
    resizeListeners = new Set();
    dispatched = new WeakSet();
    completed = 0;
    total = 0;
    loaded = 0;
    bytes = 0;
    started = false;
    boots = 0;
    settled = false;
    resolveReady;
    rejectReady;
    constructor(options, body, tree, moduleUrl, pageUrl) {
        this.options = options;
        this.body = body;
        this.tree = tree;
        this.moduleUrl = moduleUrl;
        this.pageUrl = pageUrl;
        this.audio.setVolume(options.volume?.level ?? 1);
        this.own(() => this.audio.destroy());
        if (options.volume)
            this.own(options.volume.subscribe(level => this.audio.setVolume(level)));
        this.ready = new Promise((resolve, reject) => { this.resolveReady = resolve; this.rejectReady = reject; });
        void this.ready.catch(() => { });
        this.bridge = { signal: this.controller.signal, mode: options.mode ?? 'screen', own: cleanup => this.own(cleanup), engine: engine => { this.engine = engine; this.own(() => engine.destroy()); },
            ready: () => { this.started = true; this.checkReady(); }, home: () => queueMicrotask(() => {
                if (options.onHome)
                    options.onHome();
                else if (options.standalone) {
                    if (window.parent !== window)
                        window.parent.postMessage({ type: 'haiyue-gamepad-home' }, location.origin);
                    else
                        location.assign(new URL('../../index.html', this.pageUrl).href);
                }
            }), switch: direction => queueMicrotask(() => {
                if (options.onSwitch)
                    options.onSwitch(direction);
                else if (options.standalone && window.parent !== window)
                    window.parent.postMessage({ type: 'haiyue-gamepad-' + (direction > 0 ? 'next' : 'previous') }, location.origin);
            }) };
        this.environment = this.createEnvironment();
        const resize = new ResizeObserver(() => this.resize());
        resize.observe(options.root);
        this.own(() => resize.disconnect());
        this.resize();
        const failure = new MutationObserver(() => {
            if (![body.dataset.renderStatus, body.dataset.gameStatus].some(status => status === 'failed' || status === 'error')) {
                this.checkReady();
                return;
            }
            let detail;
            try {
                const report = JSON.parse(body.querySelector('#result')?.textContent ?? '{}');
                detail = report.errors?.join('\n') || report.message || '';
            }
            catch {
                detail = '';
            }
            this.fail(new Error(body.dataset.renderError || body.dataset.gameError || detail || body.querySelector('[role="alert"],#status,#load-status,#boot')?.textContent || 'Game initialization failed.'));
        });
        failure.observe(body, { attributes: true, attributeFilter: ['data-render-status', 'data-render-error', 'data-game-status', 'data-game-error'] });
        this.own(() => failure.disconnect());
        options.signal?.addEventListener('abort', () => this.dispose(), { once: true, signal: this.controller.signal });
        if (options.signal?.aborted)
            this.dispose();
        window.addEventListener('pagehide', event => { if (!event.persisted)
            this.dispose();
        else {
            this.engine?.pauseForHost?.();
            for (const listener of this.pageHide)
                this.invoke(listener, event);
        } }, { signal: this.controller.signal });
        window.addEventListener('pageshow', event => { if (event.persisted)
            this.engine?.resumeForHost?.(); }, { signal: this.controller.signal });
        document.addEventListener('visibilitychange', () => { if (document.hidden)
            this.engine?.pauseForHost?.();
        else
            this.engine?.resumeForHost?.(); }, { signal: this.controller.signal });
        const watchdog = window.setTimeout(() => this.fail(new Error('游戏初始化超时，请重试或检查网络连接。')), 120000);
        this.own(() => window.clearTimeout(watchdog));
    }
    own(cleanup) { if (this.disposed)
        cleanup();
    else
        this.cleanups.push(cleanup); }
    progress(phase, message) { this.options.onProgress?.({ phase, message, completed: this.completed, total: this.total, loaded: this.loaded, bytes: this.bytes }); }
    fail(error) { if (!this.disposed && !this.settled) {
        this.settled = true;
        this.rejectReady(error);
    } }
    setSize(width, height) {
        if (this.disposed || !resizeGameViewport(this.options, width, height))
            return;
        this.resize();
        this.engine?.resizeToDisplaySize?.();
    }
    checkReady() {
        if (this.disposed || this.settled || !canPresentGame(this.engine, this.started, this.boots, this.total - this.completed, [this.body.dataset.renderStatus, this.body.dataset.gameStatus]))
            return;
        this.environment.requestAnimationFrame(() => {
            if (this.disposed || this.settled || !canPresentGame(this.engine, this.started, this.boots, this.total - this.completed, [this.body.dataset.renderStatus, this.body.dataset.gameStatus]))
                return;
            this.settled = true;
            this.progress('ready', '准备就绪');
            this.resolveReady();
        });
    }
    resize() {
        if (this.disposed)
            return;
        const width = this.options.width ?? (this.options.root.clientWidth || innerWidth);
        const height = this.options.height ?? (this.options.root.clientHeight || innerHeight);
        this.body.style.setProperty('--game-width', `${width}px`);
        this.body.style.setProperty('--game-height', `${height}px`);
        for (const callback of this.viewport)
            callback();
        for (const listener of this.resizeListeners)
            this.invoke(listener, new Event('resize'));
    }
    invoke(listener, event) {
        if (typeof listener === 'function')
            listener.call(this.environment.window, event);
        else
            listener.handleEvent(event);
    }
    createEnvironment(scope = this) {
        const realWindow = window, realDocument = document, page = new URL(this.pageUrl);
        let title = realDocument.title;
        const listeners = new Map();
        const bind = (target, property) => { const value = Reflect.get(target, property, target); return typeof value === 'function' && !/^[A-Z]/.test(String(property)) ? value.bind(target) : value; };
        const listen = (target, type, listener, settings) => {
            if (!listener || scope.disposed)
                return;
            if (target === realWindow && type === 'pagehide') {
                scope.pageHide.add(listener);
                return;
            }
            if (target === realWindow && type === 'resize') {
                scope.resizeListeners.add(listener);
                return;
            }
            const config = typeof settings === 'boolean' ? { capture: settings } : settings ?? {};
            const signal = config.signal ? AbortSignal.any([config.signal, scope.controller.signal]) : scope.controller.signal;
            const key = `${target === realWindow ? 'window' : 'document'}:${type}:${!!config.capture}`;
            let entries = listeners.get(listener);
            if (!entries) {
                entries = new Map();
                listeners.set(listener, entries);
            }
            if (entries.has(key))
                return;
            const wrapped = event => {
                const input = /^(?:pointer(?!lock)|mouse|touch|click|dblclick|auxclick|wheel|contextmenu|key)/.test(type);
                if (!scope.options.standalone && input && !scope.dispatched.has(event) && !event.composedPath().includes(scope.body))
                    return;
                scope.invoke(listener, event);
            };
            entries.set(key, wrapped);
            target.addEventListener(type, wrapped, { ...config, signal });
        };
        const remove = (target, type, listener, settings) => {
            if (!listener)
                return;
            scope.pageHide.delete(listener);
            scope.resizeListeners.delete(listener);
            const key = `${target === realWindow ? 'window' : 'document'}:${type}:${typeof settings === 'boolean' ? settings : !!settings?.capture}`;
            const entries = listeners.get(listener), wrapped = entries?.get(key);
            if (wrapped) {
                target.removeEventListener(type, wrapped, settings);
                entries.delete(key);
            }
        };
        const fakeScript = realDocument.createElement('script');
        fakeScript.src = this.moduleUrl;
        const locationProxy = new Proxy(page, { get(target, property) {
                if (property === 'assign' || property === 'replace')
                    return (url) => { const destination = new URL(url, page); if (destination.pathname.endsWith('/index.html') && !destination.pathname.includes('/games/'))
                        scope.options.onHome?.();
                    else
                        realWindow.location.assign(destination.href); };
                if (property === 'reload')
                    return () => realWindow.location.reload();
                return bind(target, property);
            } });
        const documentProxy = new Proxy(realDocument, { get(target, property) {
                if (property === 'title')
                    return title;
                if (property === 'body' || property === 'documentElement')
                    return scope.body;
                if (property === 'baseURI' || property === 'URL' || property === 'documentURI')
                    return scope.pageUrl;
                if (property === 'currentScript')
                    return fakeScript;
                if (property === 'defaultView')
                    return windowProxy;
                if (property === 'activeElement')
                    return scope.options.mode === 'texture' ? scope.engine?.canvas ?? scope.body : scope.tree.activeElement ?? scope.body;
                // Document retargets these owners to the outer shadow host. Games need the
                // actual scoped canvas/element to recognize mouse capture and fullscreen.
                if (property === 'pointerLockElement' || property === 'fullscreenElement')
                    return Reflect.get(scope.tree, property, scope.tree);
                if (property === 'getElementById')
                    return (id) => scope.tree.querySelector(`[id="${CSS.escape(id)}"]`);
                if (property === 'elementFromPoint' && scope.options.mode === 'texture')
                    return () => scope.engine?.canvas ?? scope.body.querySelector('canvas');
                if (property === 'elementsFromPoint' && scope.options.mode === 'texture')
                    return () => [...scope.body.querySelectorAll('canvas')];
                if (property === 'querySelector' || property === 'querySelectorAll' || property === 'elementFromPoint' || property === 'elementsFromPoint')
                    return bind(scope.tree, property);
                if (property === 'addEventListener')
                    return (type, listener, settings) => listen(/^(visibilitychange|pointerlock|fullscreen)/.test(type) ? target : scope.tree, type, listener, settings);
                if (property === 'removeEventListener')
                    return (type, listener, settings) => remove(/^(visibilitychange|pointerlock|fullscreen)/.test(type) ? target : scope.tree, type, listener, settings);
                if (property === 'dispatchEvent')
                    return (event) => (scope.engine?.canvas ?? scope.body).dispatchEvent(event);
                return bind(target, property);
            }, set(target, property, value) { if (property === 'title') {
                title = String(value);
                return true;
            } return Reflect.set(target, property, value, target); } });
        const windowProxy = new Proxy(realWindow, { get(target, property) {
                if (property === '__haiyueGameHost')
                    return scope.bridge;
                if (property === 'document')
                    return documentProxy;
                if (property === 'location')
                    return scope.options.standalone ? realWindow.location : locationProxy;
                if (['window', 'self', 'top', 'parent', 'globalThis'].includes(String(property)))
                    return windowProxy;
                if (property === 'innerWidth')
                    return scope.options.width ?? (scope.options.root.clientWidth || realWindow.innerWidth);
                if (property === 'innerHeight')
                    return scope.options.height ?? (scope.options.root.clientHeight || realWindow.innerHeight);
                if (property === 'devicePixelRatio' && scope.options.mode === 'texture')
                    return 1;
                if (property === 'dispatchEvent')
                    return (event) => {
                        if (event.type === 'resize') {
                            scope.resize();
                            return true;
                        }
                        scope.dispatched.add(event);
                        try {
                            return target.dispatchEvent(event);
                        }
                        finally {
                            scope.dispatched.delete(event);
                        }
                    };
                if (scope.environment && property in scope.environment)
                    return Reflect.get(scope.environment, property);
                if (property === 'addEventListener')
                    return (type, listener, settings) => listen(target, type, listener, settings);
                if (property === 'removeEventListener')
                    return (type, listener, settings) => remove(target, type, listener, settings);
                if (typeof property === 'string' && property.startsWith('__') && !scope.options.standalone)
                    return Reflect.get(scope.debug, property);
                return bind(target, property);
            }, set(target, property, value) { return Reflect.set(scope.options.standalone || !String(property).startsWith('__') ? target : scope.debug, property, value); },
            defineProperty(target, property, descriptor) { return Reflect.defineProperty(scope.options.standalone || !String(property).startsWith('__') ? target : scope.debug, property, descriptor); } });
        class ScopedResizeObserver extends ResizeObserver {
            constructor(callback) { super((entries, observer) => { if (!scope.disposed)
                callback(entries, observer); }); scope.own(() => this.disconnect()); }
        }
        class ScopedMutationObserver extends MutationObserver {
            constructor(callback) { super((entries, observer) => { if (!scope.disposed)
                callback(entries, observer); }); scope.own(() => this.disconnect()); }
        }
        class ScopedWorker extends Worker {
            constructor(url, settings) { super(new URL(String(url), page), settings); scope.own(() => this.terminate()); }
        }
        class ScopedImage extends Image {
            constructor(width, height) {
                super(width, height);
                const add = this.addEventListener.bind(this);
                this.addEventListener = ((type, listener, settings) => {
                    const config = typeof settings === 'boolean' ? { capture: settings } : settings ?? {};
                    add(type, listener, { ...config, signal: config.signal ? AbortSignal.any([config.signal, scope.controller.signal]) : scope.controller.signal });
                });
                scope.own(() => { this.onload = null; this.onerror = null; this.removeAttribute('src'); });
            }
            get src() { return super.src; }
            set src(value) { super.src = new URL(value, page).href; }
            async decode() { try {
                await super.decode();
                scope.controller.signal.throwIfAborted();
            }
            catch (error) {
                scope.controller.signal.throwIfAborted();
                throw error;
            } }
        }
        class ScopedAudioContext extends AudioContext {
            output;
            constructor(settings) {
                super(settings);
                scope.own(() => { if (this.state !== 'closed')
                    void this.close().catch(() => { }); });
                this.output = scope.audio.attach(this, super.destination);
            }
            get destination() { return this.output; }
        }
        const NativeEvent = Event, NativeKeyboardEvent = KeyboardEvent, NativePointerEvent = PointerEvent, NativeMouseEvent = MouseEvent, NativeWheelEvent = WheelEvent;
        class ScopedEvent extends NativeEvent {
            constructor(type, settings) { super(type, { composed: true, ...settings }); }
            static [Symbol.hasInstance](event) { return event instanceof NativeEvent; }
        }
        class ScopedKeyboardEvent extends NativeKeyboardEvent {
            constructor(type, settings) { super(type, { composed: true, ...settings }); }
            static [Symbol.hasInstance](event) { return event instanceof NativeKeyboardEvent; }
        }
        class ScopedPointerEvent extends NativePointerEvent {
            constructor(type, settings) { super(type, { composed: true, ...settings }); }
            static [Symbol.hasInstance](event) { return event instanceof NativePointerEvent; }
        }
        class ScopedMouseEvent extends NativeMouseEvent {
            constructor(type, settings) { super(type, { composed: true, ...settings }); }
            static [Symbol.hasInstance](event) { return event instanceof NativeMouseEvent; }
        }
        class ScopedWheelEvent extends NativeWheelEvent {
            constructor(type, settings) { super(type, { composed: true, ...settings }); }
            static [Symbol.hasInstance](event) { return event instanceof NativeWheelEvent; }
        }
        const requestFrame = callback => {
            if (scope.disposed)
                return 0;
            const frame = realWindow.requestAnimationFrame(time => { scope.frames.delete(frame); if (!scope.disposed)
                callback(time); });
            scope.frames.add(frame);
            return frame;
        };
        const timeout = (callback, delay, ...args) => {
            if (scope.disposed)
                return 0;
            const timer = realWindow.setTimeout(() => { scope.timers.delete(timer); if (!scope.disposed) {
                if (typeof callback === 'function')
                    callback(...args);
            } }, delay);
            scope.timers.add(timer);
            return timer;
        };
        const interval = (callback, delay, ...args) => { if (scope.disposed)
            return 0; const timer = realWindow.setInterval(callback, delay, ...args); scope.intervals.add(timer); return timer; };
        const navigatorProxy = scope.options.mode === 'texture' ? new Proxy(navigator, { get(target, property) { return property === 'maxTouchPoints' ? 5 : bind(target, property); } }) : navigator;
        const media = query => {
            const result = realWindow.matchMedia(query);
            if (scope.options.mode !== 'texture')
                return result;
            return new Proxy(result, { get(target, property) { return property === 'matches' ? deviceMediaMatches(query, windowProxy.innerWidth, windowProxy.innerHeight, clause => realWindow.matchMedia(clause).matches) : bind(target, property); } });
        };
        const logger = new Proxy(console, { get(target, property) {
                if (property !== 'error')
                    return bind(target, property);
                return (...values) => {
                    const errors = values.filter(value => value && typeof value === 'object');
                    if (scope.disposed && errors.length && errors.every(error => isGameCancellation(error))) {
                        scope.debug.cancelledInitialization = true;
                        return;
                    }
                    if (!scope.disposed && !scope.settled && errors.length)
                        scope.fail(errors[0]);
                    target.error(...values);
                };
            } });
        return { window: windowProxy, document: scope.options.standalone ? realDocument : documentProxy, location: scope.options.standalone ? realWindow.location : locationProxy, navigator: navigatorProxy,
            fetch: (input, settings) => this.fetch(input, settings), requestAnimationFrame: requestFrame, cancelAnimationFrame: frame => { scope.frames.delete(frame); realWindow.cancelAnimationFrame(frame); },
            setTimeout: timeout, clearTimeout: timer => { if (timer !== undefined)
                scope.timers.delete(timer); realWindow.clearTimeout(timer); }, setInterval: interval, clearInterval: timer => { if (timer !== undefined)
                scope.intervals.delete(timer); realWindow.clearInterval(timer); },
            ResizeObserver: ScopedResizeObserver, MutationObserver: ScopedMutationObserver, Worker: ScopedWorker, Image: ScopedImage, AudioContext: ScopedAudioContext,
            Event: ScopedEvent, KeyboardEvent: ScopedKeyboardEvent, PointerEvent: ScopedPointerEvent, MouseEvent: ScopedMouseEvent, WheelEvent: ScopedWheelEvent,
            matchMedia: media,
            console: logger,
            trackBoot: value => {
                if (value && typeof value.then === 'function') {
                    scope.boots++;
                    void Promise.resolve(value).then(() => { scope.boots--; scope.checkReady(); }, error => { scope.boots--; scope.fail(error); });
                }
                return value;
            },
            onViewportChange: callback => this.viewport.add(callback) };
    }
    async fetch(input, settings) {
        const request = input instanceof Request ? input : new URL(String(input), this.pageUrl);
        this.total++;
        this.progress('resources', `载入资源 ${this.completed} / ${this.total}`);
        try {
            const response = await fetch(request, { ...settings, signal: AbortSignal.any([this.controller.signal, ...(settings?.signal ? [settings.signal] : []), ...(input instanceof Request ? [input.signal] : [])]) });
            const total = Number(response.headers.get('content-length') ?? 0);
            if (Number.isFinite(total))
                this.bytes += total;
            if (!response.ok || !response.body) {
                this.completed++;
                this.checkReady();
                return response;
            }
            const reader = response.body.getReader();
            const body = new ReadableStream({ pull: async (controller) => {
                    try {
                        const chunk = await reader.read();
                        if (chunk.done) {
                            this.completed++;
                            this.progress('resources', `载入资源 ${this.completed} / ${this.total}`);
                            this.checkReady();
                            controller.close();
                        }
                        else {
                            this.loaded += chunk.value.byteLength;
                            this.progress('resources', `载入资源 ${this.completed} / ${this.total}`);
                            controller.enqueue(chunk.value);
                        }
                    }
                    catch (error) {
                        const failure = this.controller.signal.aborted ? this.controller.signal.reason : error;
                        controller.error(failure);
                        this.fail(failure);
                    }
                }, cancel: reason => reader.cancel(reason) });
            const result = new Response(body, { status: response.status, statusText: response.statusText, headers: response.headers });
            Object.defineProperty(result, 'url', { value: response.url });
            return result;
        }
        catch (error) {
            const failure = this.controller.signal.aborted ? this.controller.signal.reason : error;
            this.fail(failure);
            throw failure;
        }
    }
    dispose() {
        if (this.disposed)
            return;
        this.disposed = true;
        for (const listener of this.pageHide) {
            try {
                this.invoke(listener, new PageTransitionEvent('pagehide', { persisted: false }));
            }
            catch (error) {
                console.error('Game cleanup failed', error);
            }
        }
        this.pageHide.clear();
        this.controller.abort();
        for (const frame of this.frames)
            cancelAnimationFrame(frame);
        for (const timer of this.timers)
            clearTimeout(timer);
        for (const timer of this.intervals)
            clearInterval(timer);
        this.frames.clear();
        this.timers.clear();
        this.intervals.clear();
        this.resizeListeners.clear();
        this.viewport.clear();
        for (const cleanup of this.cleanups.reverse()) {
            try {
                cleanup();
            }
            catch (error) {
                console.error('Game resource cleanup failed', error);
            }
        }
        this.cleanups.length = 0;
        if (!this.settled) {
            this.settled = true;
            this.rejectReady(new DOMException('Game mount cancelled.', 'AbortError'));
        }
    }
}

function presentGameFrame(engine, texture) {
    const canvas = engine.canvas;
    if (!canvas)
        throw new Error('The game has no presentation canvas.');
    const context = canvas.getContext('webgpu');
    if (!context)
        throw new Error('The game has no WebGPU presentation context.');
    let target = context.getCurrentTexture();
    if (!(target.usage & GPUTextureUsage.COPY_DST)) {
        context.configure({ device: engine.device, format: texture.format, alphaMode: 'premultiplied', usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC | GPUTextureUsage.COPY_DST });
        target = context.getCurrentTexture();
    }
    const encoder = engine.device.createCommandEncoder({ label: 'Game RTT presentation bridge' });
    encoder.copyTextureToTexture({ texture }, { texture: target }, [Math.min(texture.width, target.width), Math.min(texture.height, target.height)]);
    engine.device.queue.submit([encoder.finish()]);
    return canvas;
}

class GameDecorations {
    body;
    source;
    bounds;
    canvas = document.createElement('canvas');
    context = this.canvas.getContext('2d');
    images = new Map();
    disposed = false;
    constructor(body, source, bounds) {
        this.body = body;
        this.source = source;
        this.bounds = bounds;
    }
    async ready() {
        this.update();
        await Promise.all([...this.images.values()].map(item => item.image.decode()));
        this.update();
    }
    image(key, signature, svg = false) {
        let item = this.images.get(key);
        if (item?.signature === signature)
            return item.ready ? item.image : null;
        if (item) {
            item.image.onload = null;
            item.image.onerror = null;
            if (item.url)
                URL.revokeObjectURL(item.url);
        }
        const image = new Image(), url = svg ? URL.createObjectURL(new Blob([signature], { type: 'image/svg+xml' })) : null;
        item = { image, signature, ready: false, url };
        this.images.set(key, item);
        image.onload = () => { if (!this.disposed)
            item.ready = true; if (url)
            URL.revokeObjectURL(url); item.url = null; };
        image.onerror = () => { if (url)
            URL.revokeObjectURL(url); item.url = null; };
        image.src = url ?? signature;
        return null;
    }
    update() {
        if (this.disposed || !this.source.width || !this.source.height)
            return;
        if (this.canvas.width !== this.source.width)
            this.canvas.width = this.source.width;
        if (this.canvas.height !== this.source.height)
            this.canvas.height = this.source.height;
        const context = this.context, bounds = this.bounds();
        context.resetTransform();
        context.clearRect(0, 0, this.canvas.width, this.canvas.height);
        context.scale(this.canvas.width / Math.max(1, bounds.width), this.canvas.height / Math.max(1, bounds.height));
        const ancestors = [];
        for (let parent = this.source.parentElement; parent && parent !== this.body; parent = parent.parentElement)
            ancestors.unshift(parent);
        for (const element of ancestors) {
            const style = getComputedStyle(element), rectangle = element.getBoundingClientRect(), left = rectangle.x - bounds.x, top = rectangle.y - bounds.y;
            if (style.backgroundColor !== 'rgba(0, 0, 0, 0)') {
                context.fillStyle = style.backgroundColor;
                context.fillRect(left, top, rectangle.width, rectangle.height);
            }
            const url = /^url\(["']?(.*?)["']?\)$/.exec(style.backgroundImage)?.[1];
            if (url) {
                const image = this.image(url, url);
                if (image)
                    context.drawImage(image, left, top, rectangle.width, rectangle.height);
            }
        }
        for (const element of this.body.querySelectorAll('img,svg')) {
            if (element.parentElement?.closest('svg'))
                continue;
            const style = getComputedStyle(element), rectangle = element.getBoundingClientRect();
            if (style.display === 'none' || style.visibility === 'hidden' || rectangle.width < 1 || rectangle.height < 1)
                continue;
            let image;
            if (element instanceof HTMLImageElement)
                image = element.complete && element.naturalWidth ? element : null;
            else {
                const clone = element.cloneNode(true);
                clone.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
                clone.removeAttribute('class');
                clone.removeAttribute('style');
                image = this.image(element, new XMLSerializer().serializeToString(clone), true);
            }
            if (!image)
                continue;
            context.save();
            context.globalAlpha = Number(style.opacity);
            context.translate(rectangle.x + rectangle.width / 2 - bounds.x, rectangle.y + rectangle.height / 2 - bounds.y);
            const matrix = new DOMMatrix(style.transform === 'none' ? undefined : style.transform);
            matrix.e = 0;
            matrix.f = 0;
            context.transform(matrix.a, matrix.b, matrix.c, matrix.d, 0, 0);
            const width = parseFloat(style.width) || rectangle.width, height = parseFloat(style.height) || rectangle.height;
            context.drawImage(image, -width / 2, -height / 2, width, height);
            context.restore();
        }
    }
    dispose() {
        this.disposed = true;
        for (const item of this.images.values()) {
            item.image.onload = null;
            item.image.onerror = null;
            if (item.url)
                URL.revokeObjectURL(item.url);
        }
        this.images.clear();
        this.canvas.width = this.canvas.height = 1;
    }
}

function createGameModule(id, moduleUrl, boot) {
    return { async mountGame(options) {
            options.signal?.throwIfAborted();
            const page = new URL(options.url ?? (moduleUrl.includes('/dist/') ? '../index.html' : './index.html'), moduleUrl);
            let body = options.root, tree = document, container = null;
            if (!options.standalone) {
                const response = await fetch(page, { signal: options.signal ?? null });
                if (!response.ok)
                    throw new Error(`Game page: HTTP ${response.status} ${page}`);
                const template = new DOMParser().parseFromString(await response.text(), 'text/html');
                options.signal?.throwIfAborted();
                container = document.createElement('div');
                container.className = 'game-mount';
                container.style.cssText = `position:relative;container-type:size;container-name:game-viewport;width:${options.width ? options.width + 'px' : '100%'};height:${options.height ? options.height + 'px' : '100%'};`;
                tree = container.attachShadow({ mode: 'open' });
                body = document.createElement('div');
                for (const attribute of template.body.attributes)
                    body.setAttribute(attribute.name, attribute.value);
                body.id = 'game-document';
                body.style.cssText += ';position:relative;width:100%;height:100%;overflow:hidden;contain:layout style;';
                for (const element of template.body.querySelectorAll('script'))
                    element.remove();
                body.append(...[...template.body.childNodes].map(node => document.importNode(node, true)));
                const sheets = await Promise.all([...template.head.querySelectorAll('style,link[rel="stylesheet"]')].map(async (sheet) => {
                    const base = sheet instanceof HTMLLinkElement ? new URL(sheet.getAttribute('href'), page).href : page.href;
                    const css = sheet instanceof HTMLLinkElement ? await fetch(base, { signal: options.signal ?? null }).then(result => { if (!result.ok)
                        throw new Error(`Game stylesheet: HTTP ${result.status}`); return result.text(); }) : sheet.textContent ?? '';
                    const style = document.createElement('style');
                    style.textContent = gameStyles(css, base, options.mode === 'texture');
                    return style;
                }));
                for (const element of body.querySelectorAll('[src],[href]'))
                    for (const attribute of ['src', 'href'])
                        if (element.hasAttribute(attribute))
                            element.setAttribute(attribute, new URL(element.getAttribute(attribute), page).href);
                options.signal?.throwIfAborted();
                tree.append(...sheets, body);
                options.root.replaceChildren(container);
            }
            const scope = new GameScope(container ? { ...options, root: container } : options, body, tree, moduleUrl, page.href);
            if (container)
                scope.own(() => container.remove());
            const bounds = new WeakMap();
            for (const canvas of body.querySelectorAll('canvas')) {
                if (!canvas.hasAttribute('tabindex'))
                    canvas.tabIndex = 0;
                if (options.mode === 'texture') {
                    const original = canvas.getBoundingClientRect.bind(canvas);
                    bounds.set(canvas, original);
                    canvas.getBoundingClientRect = () => { const rectangle = original(), parent = body.getBoundingClientRect(); return new DOMRect(rectangle.left - parent.left, rectangle.top - parent.top, rectangle.width, rectangle.height); };
                    scope.own(() => { canvas.getBoundingClientRect = original; });
                }
            }
            const pointers = new Map(), positions = new Map(), virtual = new Set(), captures = new Set(), guarded = new WeakSet();
            const guard = (canvas) => {
                if (guarded.has(canvas))
                    return;
                guarded.add(canvas);
                const set = canvas.setPointerCapture.bind(canvas), release = canvas.releasePointerCapture.bind(canvas), has = canvas.hasPointerCapture.bind(canvas);
                canvas.setPointerCapture = pointer => { if (virtual.has(pointer)) {
                    if (pointers.has(pointer))
                        captures.add(pointer);
                }
                else
                    set(pointer); };
                canvas.releasePointerCapture = pointer => { if (virtual.has(pointer))
                    captures.delete(pointer);
                else
                    release(pointer); };
                canvas.hasPointerCapture = pointer => virtual.has(pointer) ? captures.has(pointer) : has(pointer);
                scope.own(() => { canvas.setPointerCapture = set; canvas.releasePointerCapture = release; canvas.hasPointerCapture = has; });
            };
            let decorations = null;
            const instance = { id, signal: scope.controller.signal, ready: scope.ready, get canvas() { return scope.engine?.canvas ?? body.querySelector('canvas'); }, get engine() { return scope.engine; },
                get viewport() { const canvas = instance.canvas, parent = body.getBoundingClientRect(), rectangle = canvas ? (bounds.get(canvas) ?? canvas.getBoundingClientRect.bind(canvas))() : parent; return { x: (rectangle.left - parent.left) / (parent.width || 1), y: (rectangle.top - parent.top) / (parent.height || 1), width: rectangle.width / (parent.width || 1), height: rectangle.height / (parent.height || 1) }; },
                get texture() { return scope.engine?.screenTexture ?? null; }, get layers() { return [...(decorations ? [decorations.canvas] : []), ...[...body.querySelectorAll('canvas')].filter(canvas => canvas !== instance.canvas && canvas.width > 0 && canvas.height > 0 && getComputedStyle(canvas).display !== 'none')]; }, debug: scope.debug, get disposed() { return scope.disposed; }, pause: () => scope.engine?.pauseForHost?.(), resume: () => scope.engine?.resumeForHost?.(),
                dispose() { scope.dispose(); container?.remove(); },
                get audio() { return scope.audio.snapshot(); }, setVolume(level) { scope.audio.setVolume(level); },
                presentFrame() { decorations?.update(); return scope.disposed || !scope.engine || !instance.texture ? null : presentGameFrame(scope.engine, instance.texture); },
                resize(width, height) { if (scope.disposed)
                    return; scope.setSize(width, height); if (container) {
                    options.root.style.width = width + 'px';
                    options.root.style.height = height + 'px';
                } },
                pointer(type, x, y, pointerId = 7100) {
                    const canvas = instance.canvas;
                    if (!canvas || scope.disposed)
                        return;
                    guard(canvas);
                    virtual.add(pointerId);
                    const rectangle = canvas.getBoundingClientRect();
                    if (type === 'pointerdown')
                        pointers.set(pointerId, { x, y });
                    const origin = pointers.get(pointerId), previous = positions.get(pointerId), ending = type === 'pointerup' || type === 'pointercancel', buttons = origin && !ending ? 1 : 0;
                    const movementX = previous ? (x - previous.x) * rectangle.width : 0, movementY = previous ? (y - previous.y) * rectangle.height : 0;
                    positions.set(pointerId, { x, y });
                    canvas.dispatchEvent(new PointerEvent(type, { pointerId, pointerType: 'touch', isPrimary: !pointers.size || pointers.keys().next().value === pointerId, pressure: buttons ? .5 : 0, button: 0, buttons, movementX, movementY,
                        clientX: rectangle.left + x * rectangle.width, clientY: rectangle.top + y * rectangle.height, bubbles: true, composed: true, cancelable: true }));
                    const mouse = { clientX: rectangle.left + x * rectangle.width, clientY: rectangle.top + y * rectangle.height, button: 0, buttons, movementX, movementY, bubbles: true, composed: true, cancelable: true };
                    if (type !== 'pointercancel')
                        canvas.dispatchEvent(new MouseEvent(type.replace('pointer', 'mouse'), mouse));
                    if (type === 'pointerup' && origin && Math.hypot((origin.x - x) * rectangle.width, (origin.y - y) * rectangle.height) < 12)
                        canvas.dispatchEvent(new MouseEvent('click', mouse));
                    if (ending) {
                        pointers.delete(pointerId);
                        positions.delete(pointerId);
                        captures.delete(pointerId);
                    }
                },
                key(code, down) { if (!scope.disposed)
                    (instance.canvas ?? body).dispatchEvent(new KeyboardEvent(down ? 'keydown' : 'keyup', { code, key: code.startsWith('Key') ? code.slice(3).toLowerCase() : code === 'Space' ? ' ' : code, bubbles: true, composed: true, cancelable: true })); },
                wheel(x, y, deltaX, deltaY) { const canvas = instance.canvas; if (!canvas || scope.disposed)
                    return; const rectangle = canvas.getBoundingClientRect(); canvas.dispatchEvent(new WheelEvent('wheel', { clientX: rectangle.left + x * rectangle.width, clientY: rectangle.top + y * rectangle.height, deltaX, deltaY, bubbles: true, composed: true, cancelable: true })); },
            };
            scope.progress('initializing', '初始化图形与游戏资源');
            try {
                await boot(scope.environment);
                await scope.ready;
                options.signal?.throwIfAborted();
                const canvas = instance.canvas;
                if (options.mode === 'texture' && canvas && (body.querySelector('img,svg') || [...body.querySelectorAll('*')].some(element => getComputedStyle(element).backgroundImage.startsWith('url(')))) {
                    decorations = new GameDecorations(body, canvas, bounds.get(canvas) ?? canvas.getBoundingClientRect.bind(canvas));
                    scope.own(() => decorations?.dispose());
                    scope.progress('resources', '合成游戏画面素材');
                    await decorations.ready();
                    options.signal?.throwIfAborted();
                    scope.progress('ready', '准备就绪');
                }
                return instance;
            }
            catch (error) {
                const failure = scope.disposed ? scope.controller.signal.reason : error;
                instance.dispose();
                throw failure;
            }
        } };
}
function startStandalone(module, moduleUrl) {
    if (![...document.scripts].some(script => script.type === 'module' && script.src === moduleUrl))
        return;
    void module.mountGame({ root: document.body, standalone: true, url: location.href }).catch(error => { if (error instanceof DOMException && error.name === 'AbortError')
        return; document.body.dataset.renderStatus = 'failed'; console.error('Standalone game failed', error); });
}

function readGameRoute(href) {
    const query = new URL(href).searchParams, device = query.get('device');
    return { game: query.get('game'), device: device === 'pad' || device === 'phone' ? device : null };
}
function routeUrl(href, route) {
    const url = new URL(href);
    for (const [key, value] of [['game', route.game], ['device', route.device]])
        if (value)
            url.searchParams.set(key, value);
        else
            url.searchParams.delete(key);
    return url.href;
}
function gameModuleUrl(id, gamesRoot) {
    if (!/^[a-z0-9][a-z0-9-]*$/.test(id))
        throw new Error('Invalid game module id.');
    return new URL(`${id}/${id === 'gravity-maze' ? 'dist/' : ''}bundle.js`, gamesRoot).href;
}
class GameRouter {
    instance = null;
    controller = null;
    generation = 0;
    modules = new Map();
    retries = new Map();
    importer;
    constructor(importer = url => import(url)) { this.importer = importer; }
    async mount(id, url, options) {
        this.clear();
        const generation = this.generation, controller = new AbortController();
        this.controller = controller;
        const signal = options.signal ? AbortSignal.any([controller.signal, options.signal]) : controller.signal;
        options.onProgress?.({ phase: 'code', completed: 0, total: 0, loaded: 0, bytes: 0, message: '按需加载游戏代码' });
        try {
            let pending = this.modules.get(url);
            if (!pending) {
                const retry = this.retries.get(url) ?? 0, [path = '', hash] = url.split('#');
                pending = this.importer(retry ? `${path}${path.includes('?') ? '&' : '?'}haiyueRetry=${retry}${hash ? '#' + hash : ''}` : url);
                this.modules.set(url, pending);
                void pending.catch(() => { this.modules.delete(url); this.retries.set(url, retry + 1); });
            }
            signal.throwIfAborted();
            const module = await pending;
            if (generation !== this.generation)
                return null;
            signal.throwIfAborted();
            if (typeof module.mountGame !== 'function')
                throw new Error(`${id} does not export mountGame(). Rebuild the game module.`);
            const instance = await module.mountGame({ ...options, signal });
            if (generation !== this.generation || signal.aborted) {
                instance.dispose();
                return null;
            }
            this.instance = instance;
            return instance;
        }
        catch (error) {
            if (signal.aborted || generation !== this.generation)
                return null;
            throw error;
        }
    }
    clear() { this.generation++; this.controller?.abort(); this.controller = null; this.instance?.dispose(); this.instance = null; }
    dispose() { this.clear(); this.modules.clear(); this.retries.clear(); }
}

class GameNavigation {
    lifetime = new AbortController();
    changed;
    constructor(changed) {
        this.changed = changed;
        for (const type of ['popstate', 'hashchange'])
            window.addEventListener(type, () => this.sync(), { signal: this.lifetime.signal });
    }
    get route() { return readGameRoute(location.href); }
    navigate(route, replace = false) {
        history[replace ? 'replaceState' : 'pushState']({}, '', routeUrl(location.href, route));
        this.sync();
    }
    sync() { this.changed(this.route); }
    dispose() { this.lifetime.abort(); }
}

export { GameNavigation, GameRouter, createGameModule, gameModuleUrl, gameStyles, readGameRoute, routeUrl, startStandalone };
//# sourceMappingURL=game-host.js.map
