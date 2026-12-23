import { Component, type ErrorInfo, type ReactNode } from 'react';

interface WebGLBoundaryProps {
    fallback: ReactNode;
    children: ReactNode;
}

interface WebGLBoundaryState {
    hasError: boolean;
}

// Graceful fallback keeps the editorial CSS card visible if WebGL fails or context is lost.
export class WebGLBoundary extends Component<WebGLBoundaryProps, WebGLBoundaryState> {
    public state: WebGLBoundaryState = { hasError: false };

    public static getDerivedStateFromError(): WebGLBoundaryState {
        return { hasError: true };
    }

    public componentDidCatch(_error: Error, _info: ErrorInfo) {}

    public render() {
        if (this.state.hasError) {
            return this.props.fallback;
        }
        return this.props.children;
    }
}

export function canUseWebGL(): boolean {
    if (typeof window === 'undefined') {
        return false;
    }
    try {
        const canvas = document.createElement('canvas');
        return Boolean(canvas.getContext('webgl2') || canvas.getContext('webgl'));
    } catch {
        return false;
    }
}
