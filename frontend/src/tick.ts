import { createSignal, createRoot, onCleanup } from "solid-js";

const now = createRoot(() => {
    const [current, setCurrent] = createSignal(Date.now());

    const id = window.setInterval(() => {
        setCurrent(Date.now());
    }, 1000);

    onCleanup(() => window.clearInterval(id));

    return current;
});

export function useGlobalNow() {
    return now;
}
