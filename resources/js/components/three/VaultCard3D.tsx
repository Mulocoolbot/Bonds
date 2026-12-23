import { Text, useGLTF } from '@react-three/drei';
import { Canvas, useFrame, useThree } from '@react-three/fiber';
import { Suspense, useEffect, useMemo, useRef, useState } from 'react';
import { ExtrudeGeometry, type Group, Shape } from 'three';
import { MODEL_PATHS, useModelAvailability } from '@/components/three/gltfTypes';
import { WebGLBoundary, canUseWebGL } from '@/components/three/WebGLBoundary';

interface VaultCard3DProps {
    walletName: string;
    memberInitials: string[];
    accountIdentifier: string | null;
    syncActive: boolean;
}

function createRoundedCardGeometry(): ExtrudeGeometry {
    const width = 3.36;
    const height = 2.08;
    const radius = 0.16;
    const hw = width / 2;
    const hh = height / 2;

    const shape = new Shape();
    shape.moveTo(-hw + radius, -hh);
    shape.lineTo(hw - radius, -hh);
    shape.quadraticCurveTo(hw, -hh, hw, -hh + radius);
    shape.lineTo(hw, hh - radius);
    shape.quadraticCurveTo(hw, hh, hw - radius, hh);
    shape.lineTo(-hw + radius, hh);
    shape.quadraticCurveTo(-hw, hh, -hw, hh - radius);
    shape.lineTo(-hw, -hh + radius);
    shape.quadraticCurveTo(-hw, -hh, -hw + radius, -hh);

    const geometry = new ExtrudeGeometry(shape, {
        depth: 0.055,
        bevelEnabled: true,
        bevelThickness: 0.018,
        bevelSize: 0.018,
        bevelSegments: 3,
    });
    geometry.center();
    return geometry;
}

function GltfVaultCard() {
    const { scene } = useGLTF(MODEL_PATHS.vaultCard);
    return <primitive object={scene} />;
}

interface CardSceneProps extends VaultCard3DProps {
    hasGltf: boolean;
    targetTilt: { x: number; y: number };
}

function VaultCardScene({
    walletName,
    memberInitials,
    accountIdentifier,
    syncActive,
    hasGltf,
    targetTilt,
}: CardSceneProps) {
    const groupRef = useRef<Group>(null);
    const { invalidate } = useThree();
    const geometry = useMemo(() => createRoundedCardGeometry(), []);

    useEffect(() => {
        return () => geometry.dispose();
    }, [geometry]);

    useFrame(() => {
        const group = groupRef.current;
        if (!group) {
            return;
        }
        const nextX = group.rotation.x + (targetTilt.x - group.rotation.x) * 0.14;
        const nextY = group.rotation.y + (targetTilt.y - group.rotation.y) * 0.14;
        group.rotation.x = nextX;
        group.rotation.y = nextY;
        if (Math.abs(targetTilt.x - nextX) > 0.001 || Math.abs(targetTilt.y - nextY) > 0.001) {
            invalidate();
        }
    });

    const initialsText = memberInitials.slice(0, 4).join('  ');
    const idText = accountIdentifier ? `Superbank · ${accountIdentifier}` : 'Menunggu ID Rekening';

    return (
        <>
            <ambientLight intensity={0.9} />
            <directionalLight position={[4, 5, 6]} intensity={1.6} color="#F4F4F5" />
            <directionalLight position={[-4, -2, 3]} intensity={0.55} color="#A1A1AA" />

            <group ref={groupRef}>
                {hasGltf ? (
                    <Suspense fallback={null}>
                        <GltfVaultCard />
                    </Suspense>
                ) : (
                    <>
                        <mesh geometry={geometry}>
                            <meshStandardMaterial color="#16161B" metalness={0.38} roughness={0.56} />
                        </mesh>
                        <mesh position={[0, 0, 0.047]}>
                            <planeGeometry args={[3.04, 1.76]} />
                            <meshStandardMaterial color="#121216" metalness={0.22} roughness={0.68} />
                        </mesh>
                    </>
                )}

                <Text
                    position={[-1.36, 0.62, 0.056]}
                    anchorX="left"
                    anchorY="middle"
                    fontSize={0.11}
                    letterSpacing={0.12}
                    color="#A1A1AA"
                >
                    BONDS
                </Text>

                <Text
                    position={[1.36, 0.62, 0.056]}
                    anchorX="right"
                    anchorY="middle"
                    fontSize={0.09}
                    color={syncActive ? '#6F9E83' : '#A1A1AA'}
                >
                    {syncActive ? 'SYNC AKTIF' : 'MENUNGGU EMAIL'}
                </Text>

                <Text
                    position={[-1.36, 0.08, 0.056]}
                    anchorX="left"
                    anchorY="middle"
                    maxWidth={2.7}
                    fontSize={0.2}
                    color="#F4F4F5"
                >
                    {walletName}
                </Text>

                <Text position={[-1.36, -0.62, 0.056]} anchorX="left" anchorY="middle" fontSize={0.105} color="#A1A1AA">
                    {idText}
                </Text>

                <Text
                    position={[1.36, -0.62, 0.056]}
                    anchorX="right"
                    anchorY="middle"
                    fontSize={0.105}
                    letterSpacing={0.06}
                    color="#F4F4F5"
                >
                    {initialsText}
                </Text>
            </group>
        </>
    );
}

function VaultCardFallback({ walletName, memberInitials, accountIdentifier, syncActive }: VaultCard3DProps) {
    return (
        <div className="flex h-48 w-full flex-col justify-between rounded-2xl border border-white/[0.1] bg-[#141417] p-5">
            <div className="flex items-center justify-between gap-2">
                <span className="text-[11px] font-medium uppercase tracking-[0.14em] text-[#A1A1AA]">Bonds</span>
                <span className={`text-[11px] font-medium ${syncActive ? 'text-[#6F9E83]' : 'text-[#A1A1AA]'}`}>
                    {syncActive ? 'Auto Superbank Aktif' : 'Menunggu Setup Email'}
                </span>
            </div>
            <p className="truncate text-lg font-semibold tracking-tight text-[#F4F4F5]">{walletName}</p>
            <div className="flex items-center justify-between gap-3">
                <span className="text-xs text-[#A1A1AA]">
                    {accountIdentifier ? `Superbank · ${accountIdentifier}` : 'Menunggu ID rekening'}
                </span>
                <div className="flex -space-x-1.5">
                    {memberInitials.slice(0, 4).map((initials, index) => (
                        <span
                            key={`${initials}-${index}`}
                            className="flex h-7 w-7 items-center justify-center rounded-full border border-[#0B0B0D] bg-[#1C1C21] text-[10px] font-semibold text-[#F4F4F5]"
                        >
                            {initials}
                        </span>
                    ))}
                </div>
            </div>
        </div>
    );
}

export function VaultCard3D(props: VaultCard3DProps) {
    const [webglReady, setWebglReady] = useState(false);
    const [tilt, setTilt] = useState({ x: 0.04, y: -0.06 });
    const hasGltf = useModelAvailability(MODEL_PATHS.vaultCard);

    useEffect(() => {
        setWebglReady(canUseWebGL());
    }, []);

    const fallback = <VaultCardFallback {...props} />;

    if (!webglReady) {
        return fallback;
    }

    return (
        <div
            className="h-48 w-full overflow-hidden rounded-2xl border border-white/[0.08] bg-[#111114]"
            onPointerMove={(event) => {
                const rect = event.currentTarget.getBoundingClientRect();
                const nx = (event.clientX - rect.left) / rect.width - 0.5;
                const ny = (event.clientY - rect.top) / rect.height - 0.5;
                setTilt({ x: ny * 0.22, y: nx * 0.28 });
            }}
            onPointerLeave={() => setTilt({ x: 0.04, y: -0.06 })}
        >
            <WebGLBoundary fallback={fallback}>
                <Suspense fallback={fallback}>
                    {/* frameloop="demand" keeps mobile GPU idle except during tilt changes. */}
                    <Canvas frameloop="demand" dpr={[1, 1.5]} camera={{ position: [0, 0, 4.4], fov: 36 }}>
                        <VaultCardScene {...props} hasGltf={hasGltf} targetTilt={tilt} />
                    </Canvas>
                </Suspense>
            </WebGLBoundary>
        </div>
    );
}
