import { useCallback, useEffect, useState } from 'react';

const STORAGE_KEY = 'bonds:privacy-mode';
const SYNC_EVENT = 'bonds:privacy-mode-change';

export function usePrivacyMode(): [boolean, () => void] {
    const [masked, setMasked] = useState<boolean>(false);

    useEffect(() => {
        try {
            setMasked(window.localStorage.getItem(STORAGE_KEY) === '1');
        } catch {
            setMasked(false);
        }

        const onSync = (event: Event) => {
            const custom = event as CustomEvent<boolean>;
            setMasked(Boolean(custom.detail));
        };

        window.addEventListener(SYNC_EVENT, onSync);
        return () => window.removeEventListener(SYNC_EVENT, onSync);
    }, []);

    const toggle = useCallback(() => {
        setMasked((prev) => {
            const next = !prev;
            try {
                window.localStorage.setItem(STORAGE_KEY, next ? '1' : '0');
            } catch {}
            window.dispatchEvent(new CustomEvent<boolean>(SYNC_EVENT, { detail: next }));
            return next;
        });
    }, []);

    return [masked, toggle];
}
