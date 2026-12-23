import { Text, useGLTF } from '@react-three/drei';
import { Canvas, useFrame, useThree } from '@react-three/fiber';
import { Suspense, useEffect, useMemo, useRef, useState } from 'react';
import { ExtrudeGeometry, type Group, Shape } from 'three';
import { MODEL_PATHS, useModelAvailability } from '@/components/three/gltfTypes';
import { WebGLBoundary, canUseWebGL } from '@/components/three/WebGLBoundary';

interface InvitationPass3DProps {
    walletName: string;
    inviterName: string;
}

function createPassGeometry(): ExtrudeGeometry {
    const width = 3.2;
    const height = 1.9;
    const radius = 0.14;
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
        depth: 0.05,
        bevelEnabled: true,
        bevelThickness: 0.016,
        bevelSize: 0.016,
        bevelSegments: 3,
    });
    geometry.center();
    return geometry;
}

function GltfInvitationPass() {
    const { scene } = useGLTF(MODEL_PATHS.invitationPass);
    return <primitive object={scene} />;
}

function PassScene({
    walletName,
    inviterName,
    hasGltf,
    targetTilt,
}: InvitationPass3DProps & { hasGltf: boolean; targetTilt: { x: number; y: number } }) {
    const groupRef = useRef<Group>(null);
    const { invalidate } = useThree();
    const geometry = useMemo(() => createPassGeometry(), []);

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

    return (
        <>
            <ambientLight intensity={0.95} />
            <directionalLight position={[4, 5, 6]} intensity={1.5} color="#F4F4F5" />
            <directionalLight position={[-3, -2, 3]} intensity={0.5} color="#A1A1AA" />
            <group ref={groupRef}>
                {hasGltf ? (
                    <Suspense fallback={null}>
                        <GltfInvitationPass />
                    </Suspense>
                ) : (
                    <>
                        <mesh geometry={geometry}>
                            <meshStandardMaterial color="#18181D" metalness={0.4} roughness={0.52} />
                        </mesh>
                        <mesh position={[0, 0, 0.044]}>
                            <planeGeometry args={[2.9, 1.62]} />
                            <meshStandardMaterial color="#121216" metalness={0.2} roughness={0.68} />
                        </mesh>
                    </>
                )}

                <Text
                    position={[-1.28, 0.56, 0.052]}
                    anchorX="left"
                    anchorY="middle"
                    fontSize={0.095}
                    letterSpacing={0.14}
                    color="#A1A1AA"
                >
                    INVITATION PASS
                </Text>

                <Text
                    position={[-1.28, 0.06, 0.052]}
                    anchorX="left"
                    anchorY="middle"
                    maxWidth={2.5}
                    fontSize={0.2}
                    color="#F4F4F5"
                >
                    {walletName}
                </Text>

                <Text position={[-1.28, -0.54, 0.052]} anchorX="left" anchorY="middle" fontSize={0.105} color="#A1A1AA">
                    {`Diundang oleh ${inviterName}`}
                </Text>
            </group>
        </>
    );
}

function PassFallback({ walletName, inviterName }: InvitationPass3DProps) {
    return (
        <div className="flex h-44 w-full flex-col justify-between rounded-2xl border border-white/[0.1] bg-[#141417] p-5">
            <span className="text-[11px] font-medium uppercase tracking-[0.14em] text-[#A1A1AA]">Invitation Pass</span>
            <p className="truncate text-xl font-semibold tracking-tight text-[#F4F4F5]">{walletName}</p>
            <p className="text-xs text-[#A1A1AA]">Diundang oleh {inviterName}</p>
        </div>
    );
}

export function InvitationPass3D(props: InvitationPass3DProps) {
    const [webglReady, setWebglReady] = useState(false);
    const [tilt, setTilt] = useState({ x: 0.05, y: -0.08 });
    const hasGltf = useModelAvailability(MODEL_PATHS.invitationPass);

    useEffect(() => {
        setWebglReady(canUseWebGL());
    }, []);

    const fallback = <PassFallback {...props} />;
    if (!webglReady) {
        return fallback;
    }

    return (
        <div
            className="h-44 w-full overflow-hidden rounded-2xl border border-white/[0.08] bg-[#111114]"
            onPointerMove={(event) => {
                const rect = event.currentTarget.getBoundingClientRect();
                const nx = (event.clientX - rect.left) / rect.width - 0.5;
                const ny = (event.clientY - rect.top) / rect.height - 0.5;
                setTilt({ x: ny * 0.22, y: nx * 0.28 });
            }}
            onPointerLeave={() => setTilt({ x: 0.05, y: -0.08 })}
        >
            <WebGLBoundary fallback={fallback}>
                <Suspense fallback={fallback}>
                    {/* frameloop="demand" keeps mobile GPU idle except during tilt changes. */}
                    <Canvas frameloop="demand" dpr={[1, 1.5]} camera={{ position: [0, 0, 4.1], fov: 36 }}>
                        <PassScene {...props} hasGltf={hasGltf} targetTilt={tilt} />
                    </Canvas>
                </Suspense>
            </WebGLBoundary>
        </div>
    );
}
