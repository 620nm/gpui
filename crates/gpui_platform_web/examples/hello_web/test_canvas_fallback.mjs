import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const origin = new URL(process.argv[2] ?? "http://127.0.0.1:8080").origin;
const chrome = process.env.CHROME ??
    (process.platform === "darwin"
        ? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
        : "chromium");
const output = process.env.GPUI_BROWSER_OUTPUT ?? path.join(
    path.dirname(fileURLToPath(import.meta.url)),
    "target",
    "canvas-fallback-test",
    String(Date.now()),
);
fs.mkdirSync(output, { recursive: true });
const log = fs.openSync(path.join(output, "chrome.log"), "w");
const browser = spawn(chrome, [
    "--headless=new",
    "--no-first-run",
    "--no-default-browser-check",
    "--remote-debugging-port=0",
    `--user-data-dir=${path.join(output, "profile")}`,
    "about:blank",
], { stdio: ["ignore", log, log] });
let launchError;
browser.on("error", error => { launchError = error; });
const delay = milliseconds => new Promise(resolve => setTimeout(resolve, milliseconds));
let socket;

try {
    let port;
    for (let attempt = 0; attempt < 100; attempt++) {
        if (launchError) throw launchError;
        if (browser.exitCode !== null) throw new Error(`Chrome exited; see ${output}/chrome.log`);
        const portFile = path.join(output, "profile", "DevToolsActivePort");
        if (fs.existsSync(portFile)) {
            port = fs.readFileSync(portFile, "utf8").split("\n")[0];
            break;
        }
        await delay(100);
    }
    assert.ok(port, "Chrome did not start");
    const pages = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    socket = new WebSocket(pages.find(page => page.type === "page").webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
        socket.addEventListener("open", resolve, { once: true });
        socket.addEventListener("error", reject, { once: true });
    });

    let nextId = 0;
    const pending = new Map();
    const errors = [];
    socket.addEventListener("message", ({ data }) => {
        const message = JSON.parse(data);
        if (message.id) {
            const request = pending.get(message.id);
            if (!request) return;
            pending.delete(message.id);
            clearTimeout(request.timer);
            if (message.error) request.reject(new Error(JSON.stringify(message.error)));
            else request.resolve(message.result);
        } else if (message.method === "Runtime.exceptionThrown" ||
            (message.method === "Runtime.consoleAPICalled" && message.params.type === "error") ||
            (message.method === "Log.entryAdded" && message.params.entry.text.includes("willReadFrequently"))) {
            errors.push(message.params);
        }
    });
    const call = (method, params = {}) => new Promise((resolve, reject) => {
        const id = ++nextId;
        const timer = setTimeout(() => {
            pending.delete(id);
            reject(new Error(`Timed out: ${method}`));
        }, 15000);
        timer.unref();
        pending.set(id, { resolve, reject, timer });
        socket.send(JSON.stringify({ id, method, params }));
    });
    const evaluate = async expression => {
        const result = await call("Runtime.evaluate", {
            expression, returnByValue: true, awaitPromise: true,
        });
        assert.equal(result.exceptionDetails, undefined, JSON.stringify(result.exceptionDetails));
        return result.result.value;
    };
    await call("Runtime.enable");
    await call("Page.enable");
    await call("Log.enable");
    await call("Emulation.setDeviceMetricsOverride", {
        width: 1280, height: 900, deviceScaleFactor: 1, mobile: false,
    });
    await call("Page.addScriptToEvaluateOnNewDocument", { source: `
        window.canvasCalls = [];
        for (const name of ["measureText", "fillText"]) {
            const original = OffscreenCanvasRenderingContext2D.prototype[name];
            OffscreenCanvasRenderingContext2D.prototype[name] = function(...args) {
                canvasCalls.push({
                    type: name, text: args[0], font: this.font,
                    willReadFrequently: this.getContextAttributes().willReadFrequently,
                });
                return original.apply(this, args);
            };
        }
    ` });
    await call("Page.navigate", { url: `${origin}/input` });
    for (let attempt = 0; attempt < 150; attempt++) {
        if (await evaluate('!!document.querySelector("textarea")')) break;
        await delay(100);
    }
    assert.ok(await evaluate('!!document.querySelector("textarea")'), "Input example did not launch");
    await evaluate(`(async () => {
        const tests = await import("/font-fallback-test.js");
        await tests.default();
        tests.test_missing_glyph_notifications();
    })()`);
    await evaluate("canvasCalls.length = 0");
    await evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
    // Read GPUI's buffer through its Copy action without changing the system clipboard.
    await evaluate(`
        window.copiedText = "";
        Object.defineProperty(navigator.clipboard, "writeText", {
            value: async text => { copiedText = text; },
        });
        window.sendKey = (key, metaKey = false) => {
            for (const type of ["keydown", "keyup"]) {
                document.querySelector("textarea").dispatchEvent(
                    new KeyboardEvent(type, { key, metaKey, bubbles: true, cancelable: true }),
                );
            }
        };
    `);
    const key = (key, meta = false) => evaluate(`sendKey(${JSON.stringify(key)}, ${meta})`);
    const insert = text => call("Input.insertText", { text });
    const replaceAll = async text => {
        await key("a", true);
        // Exercise a browser replacement, not an append before GPUI mirrors Select All.
        await evaluate(`(async () => {
            const input = document.querySelector("textarea");
            while (!input.value || input.selectionStart !== 0 || input.selectionEnd !== input.value.length) {
                await new Promise(requestAnimationFrame);
            }
        })()`);
        await insert(text);
    };
    const readText = async () => {
        await key("a", true);
        await evaluate('copiedText = ""');
        await key("c", true);
        const text = await evaluate("copiedText");
        await key("ArrowRight");
        return text;
    };
    const rasterCount = text => evaluate(
        `canvasCalls.filter(call => call.type === "fillText" && call.text === ${JSON.stringify(text)}).length`,
    );

    // A pointer just outside the header must not round into its focusable
    // parent at x = 0 and take focus away from the editor.
    const stillEditing = await evaluate(`(async () => {
        const canvas = document.querySelector("canvas");
        for (const type of ["pointerdown", "pointerup"]) {
            const event = new PointerEvent(type, {
                pointerType: "mouse", button: 0, bubbles: true, cancelable: true,
            });
            Object.defineProperties(event, {
                offsetX: { value: -0.5 }, offsetY: { value: 10 },
            });
            canvas.dispatchEvent(event);
        }
        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
        return !document.querySelector("textarea").readOnly;
    })()`);
    assert.ok(stillEditing, "A fractional pointer outside the canvas should miss the header");

    await insert("Hello ©");
    await delay(200);
    assert.equal(await evaluate("canvasCalls.length"), 0, "Bundled glyphs should not use Canvas");
    const mirrorBounds = () => evaluate(`(async () => {
        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
        const mirror = document.querySelector("textarea");
        const { left, top, height } = mirror.getBoundingClientRect();
        return { left, top, height, pointerEvents: getComputedStyle(mirror).pointerEvents };
    })()`);
    const afterText = await mirrorBounds();
    assert.equal(afterText.pointerEvents, "none", "The IME mirror must not intercept canvas clicks");
    assert.ok(afterText.top > 0 && afterText.height > 1, "The mirror should cover the input line");
    await key("ArrowLeft");
    assert.ok((await mirrorBounds()).left < afterText.left, "The IME mirror should follow the caret");
    await replaceAll("Hello!");
    assert.equal(await readText(), "Hello!");
    await replaceAll("😀😀😀");
    await delay(200);
    assert.equal(await rasterCount("😀"), 1, "Repeated emoji should share one atlas image");
    assert.equal(await readText(), "😀😀😀");
    await key("ArrowLeft");
    await key("ArrowRight");
    await delay(200);
    assert.equal(await rasterCount("😀"), 1, "Caret movement should not rerasterize emoji");

    await replaceAll("🕸🕸🕸");
    await delay(200);
    assert.equal(await rasterCount("🕸"), 1, "Repeated text-default emoji should share one atlas image");
    assert.equal(await readText(), "🕸🕸🕸");
    await key("ArrowLeft");
    await key("ArrowRight");
    await delay(200);
    assert.equal(await rasterCount("🕸"), 1, "Caret movement should not rerasterize text-default emoji");

    const text = "A中文 が か\u3099 각 각 🕸 🕸\uFE0F 🕸\uFE0E 🕸 😀 ❤️ 👍🏽 🇯🇵 1️⃣ 👩‍💻 👨‍👩‍👧‍👦Z";
    await key("a", true);
    await insert(text);
    await delay(200);
    assert.equal(await readText(), text);
    for (const grapheme of ["🕸", "🕸\uFE0F", "🕸\uFE0E", "❤️", "👍🏽", "🇯🇵", "1️⃣", "👩‍💻", "👨‍👩‍👧‍👦"]) {
        assert.ok(await rasterCount(grapheme) > 0, `Missing whole-grapheme raster: ${grapheme}`);
    }
    for (const grapheme of ["中", "文", "が", "か\u3099", "각", "각"]) {
        assert.equal(await rasterCount(grapheme), 0, `Default policy should not rasterize CJK: ${grapheme}`);
    }
    assert.ok(
        await evaluate("canvasCalls.every(call => call.willReadFrequently === true)"),
        "Glyph canvases should be configured for frequent readback",
    );
    const screenshot = await call("Page.captureScreenshot", { format: "png" });
    fs.writeFileSync(path.join(output, "input.png"), Buffer.from(screenshot.data, "base64"));
    await key("Backspace");
    await key("Backspace");
    assert.equal(await readText(), text.slice(0, -"👨‍👩‍👧‍👦Z".length));

    // The textarea turns a carriage return into a line feed. The document must keep it.
    await key("a", true);
    await evaluate(`{
        const clipboardData = new DataTransfer();
        clipboardData.setData("text/plain", "one\\rtwo");
        document.querySelector("textarea").dispatchEvent(
            new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true }),
        );
    }`);
    // A key press makes GPUI write the new text into the textarea.
    await key("ArrowRight");
    await delay(200);
    await insert("!");
    await delay(200);
    assert.equal(await readText(), "one\rtwo!");

    await key("a", true);
    await evaluate("canvasCalls = []");
    await insert("ش");
    await delay(200);
    assert.equal(await evaluate("canvasCalls.length"), 0, "Unsupported scripts should stay native");
    // Press the header and hold: pointerup would independently refresh the
    // mirror and hide a missing sync when the text input loses focus.
    const mirrorValue = () => evaluate('document.querySelector("textarea").value');
    assert.equal(await mirrorValue(), "ش");
    const press = { x: 10, y: 10, button: "left", clickCount: 1 };
    await call("Input.dispatchMouseEvent", { ...press, type: "mousePressed", buttons: 1 });
    await evaluate(`(async () => {
        const mirror = document.querySelector("textarea");
        for (let frame = 0; frame < 60 && mirror.value; frame++) {
            await new Promise(resolve => requestAnimationFrame(resolve));
        }
    })()`);
    assert.equal(await mirrorValue(), "", "Losing GPUI focus should clear the IME mirror");
    await call("Input.dispatchMouseEvent", { ...press, type: "mouseReleased" });

    // A page or frame without the focus still shows the cursor of what is under the pointer.
    await evaluate(`
        document.hasFocus = () => false;
        dispatchEvent(new Event("blur"));
    `);
    const cursors = new Set();
    for (let y = 5; y < 200; y += 10) {
        await call("Input.dispatchMouseEvent", { type: "mouseMoved", x: 100, y });
        await delay(30);
        cursors.add(await evaluate("getComputedStyle(document.body).cursor"));
    }
    assert.ok(cursors.has("text"), "The text input should show a text cursor without the focus");

    await call("Page.navigate", { url: origin });
    for (let attempt = 0; attempt < 150; attempt++) {
        if (await evaluate('location.pathname === "/" && document.readyState === "complete"')) break;
        await delay(100);
    }
    await evaluate(`(async () => {
        const existing = document.createElement("div");
        existing.id = "gpui-a11y-container-0";
        document.body.append(existing);
        const fixture = await import("/mirror-test.js");
        await fixture.default();
        window.waitForMirror = async predicate => {
            for (let frame = 0; frame < 300; frame++) {
                if (predicate()) return;
                await new Promise(resolve => requestAnimationFrame(resolve));
            }
            throw new Error("Timed out waiting for the input mirror");
        };
        await waitForMirror(() => document.querySelector("textarea")?.value === "one");
        document.querySelector("button").click();
        window.field = label => document.querySelector('[aria-label="' + label + '"]');
        await waitForMirror(() => field("second"));
    })()`);
    const checkAccessibleFocus = async label => {
        const targetId = await evaluate(`(() => {
            const target = field("${label}");
            const mirror = document.activeElement;
            const id = mirror.getAttribute("aria-controls");
            if (!id || document.querySelectorAll("#" + CSS.escape(id)).length !== 1) return null;
            const controlled = document.getElementById(id);
            return controlled?.contains(target) ? target.id : null;
        })()`);
        assert.ok(targetId, `The active input should control the subtree containing ${label}`);
        const { nodes } = await call("Accessibility.getFullAXTree");
        const focused = nodes.find(node => node.role?.value === "textbox" &&
            node.properties?.some(property => property.name === "focused" && property.value.value));
        const descendant = focused?.properties.find(property => property.name === "activedescendant");
        assert.equal(descendant?.value.relatedNodes?.[0]?.idref, targetId, label);
    };
    await checkAccessibleFocus("one");
    // Accessibility clicks move GPUI focus without pointerup or keydown,
    // either of which would independently schedule an IME sync.
    for (const [text, type, sameElement] of [
        ["second", "textarea", true],
        ["third", "password", false],
        ["four", "password", true],
        ["one", "textarea", false],
    ]) {
        const state = await evaluate(`(async () => {
            const previous = document.activeElement;
            let blurred = false;
            previous.addEventListener("blur", () => { blurred = true; }, { once: true });
            const target = field("${text}");
            target.click();
            await waitForMirror(() => document.activeElement.getAttribute("aria-activedescendant") === target.id);
            await waitForMirror(() => document.activeElement.value === "${text}");
            const mirror = document.activeElement;
            return [mirror.type, mirror.selectionStart, mirror.selectionEnd, blurred];
        })()`);
        assert.deepEqual(state, [type, text.length, text.length, !sameElement], text);
        await checkAccessibleFocus(text);
    }
    assert.deepEqual(errors, [], "Browser reported errors");
    console.log(`Canvas fallback checks passed. Screenshot and browser log: ${output}`);
} finally {
    socket?.close();
    browser.kill();
    fs.closeSync(log);
}
