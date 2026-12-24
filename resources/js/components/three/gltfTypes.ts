import { useGLTF } from '@react-three/drei';
import { useEffect, useState } from 'react';
import type { Mesh, MeshStandardMaterial } from 'three';

export const DRACO_DECODER_PATH = '/draco/';

export const MODEL_PATHS = {
    vaultCard: '/models/vault-card.glb',
    invitationPass: '/models/invitation-pass.glb',
} as const;

useGLTF.setDecoderPath(DRACO_DECODER_PATH);

export interface BondsCardGLTF {
    nodes: {
        VaultCard?: Mesh;
        InvitationPass?: Mesh;
    };
    materials: {
        Obsidian_Matte?: MeshStandardMaterial;
        Bezel_Titanium?: MeshStandardMaterial;
        Chip_Gunmetal?: MeshStandardMaterial;
        Accent_Sage?: MeshStandardMaterial;
    };
}

interface ModelAvailability {
    vaultCard: boolean;
    invitationPass: boolean;
}

const DEFAULT_AVAILABILITY: ModelAvailability = {
    vaultCard: true,
    invitationPass: true,
};

let availabilityPromise: Promise<ModelAvailability> | null = null;
let cachedAvailability: ModelAvailability | null = null;

function fetchAvailability(): Promise<ModelAvailability> {
    if (!availabilityPromise) {
        availabilityPromise = fetch('/models/availability.json', { headers: { Accept: 'application/json' } })
            .then((response) => (response.ok ? (response.json() as Promise<ModelAvailability>) : DEFAULT_AVAILABILITY))
            .catch(() => DEFAULT_AVAILABILITY)
            .then((result) => {
                cachedAvailability = result;
                return result;
            });
    }
    return availabilityPromise;
}

export function useModelAvailability(url: string): boolean {
    const key: keyof ModelAvailability = url === MODEL_PATHS.vaultCard ? 'vaultCard' : 'invitationPass';
    const [available, setAvailable] = useState<boolean>(() => cachedAvailability?.[key] ?? true);

    useEffect(() => {
        if (cachedAvailability) {
            setAvailable(cachedAvailability[key]);
            return;
        }
        let cancelled = false;
        void fetchAvailability().then((result) => {
            if (!cancelled) {
                setAvailable(result[key]);
            }
        });
        return () => {
            cancelled = true;
        };
    }, [key]);

    return available;
}
