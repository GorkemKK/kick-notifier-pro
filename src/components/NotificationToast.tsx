import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { motion } from 'framer-motion';
import { MonitorPlay, X } from 'lucide-react';

interface PendingNotification {
    title: string;
    body: string;
    icon: string;
    slug: string;
    style: 'transient' | 'persistent';
    lang: 'tr' | 'en';
}

export default function NotificationToast() {
    const [notification, setNotification] = useState<PendingNotification | null>(null);

    useEffect(() => {
        let cancelled = false;
        invoke<PendingNotification | null>('get_pending_notification')
            .then((data) => {
                if (cancelled || !data) return;
                setNotification(data);
                // Reveal window via Win32 SW_SHOWNOACTIVATE so fullscreen games are never Alt+Tabbed
                invoke('notification_ready').catch(console.error);
            })
            .catch(console.error);
        return () => { cancelled = true; };
    }, []);

    const closeToast = () => {
        getCurrentWindow().close().catch(console.error);
    };

    const handleCardClick = () => {
        if (notification?.slug) {
            invoke('open_external', { url: `https://kick.com/${notification.slug}` }).catch(console.error);
        }
        closeToast();
    };

    if (!notification) return null;

    const badgeText = notification.lang === 'tr' ? 'CANLI' : 'LIVE';

    return (
        <div className="flex h-screen w-screen bg-transparent p-2 overflow-hidden select-none font-sans">
            <motion.div
                initial={{ opacity: 0, x: 40, scale: 0.96 }}
                animate={{ opacity: 1, x: 0, scale: 1 }}
                transition={{ type: 'spring', stiffness: 320, damping: 26 }}
                onClick={handleCardClick}
                className="bg-[#0B0E0F]/85 backdrop-blur-xl border border-[#00E701]/30 rounded-2xl p-3.5 w-full h-full shadow-[0_10px_30px_rgba(0,0,0,0.65)] relative overflow-hidden flex items-center cursor-pointer hover:border-[#00E701]/60 transition-colors"
            >
                {/* Glowing accent */}
                <div className="absolute top-0 right-0 w-32 h-32 bg-[#00E701]/20 blur-3xl rounded-full -translate-y-1/2 translate-x-1/2 pointer-events-none" />

                <div className="flex items-center gap-3.5 w-full z-10 min-w-0">
                    <div className="relative shrink-0">
                        <img
                            src={notification.icon || 'logo.png'}
                            alt=""
                            className="w-12 h-12 rounded-full border-2 border-[#00E701] object-cover bg-gray-900"
                            onError={(e) => {
                                e.currentTarget.onerror = null;
                                e.currentTarget.src = 'logo.png';
                            }}
                        />
                        <div className="absolute -bottom-1 -right-1 bg-[#00E701] rounded-md px-1.5 py-0.5 text-[9px] font-bold text-black border border-black uppercase tracking-wider">
                            {badgeText}
                        </div>
                    </div>

                    <div className="flex-1 min-w-0 pr-5">
                        <h3 className="text-white font-bold text-sm truncate">{notification.title}</h3>
                        <p className="text-gray-300 text-xs truncate mt-0.5 leading-snug">{notification.body}</p>
                    </div>
                </div>

                <MonitorPlay className="absolute -bottom-2 -right-2 w-14 h-14 text-white/5 rotate-[-15deg] pointer-events-none z-0" />

                <button
                    onClick={(e) => {
                        e.stopPropagation();
                        closeToast();
                    }}
                    className="absolute top-2 right-2 p-1 text-gray-400 hover:text-white hover:bg-white/10 rounded-lg transition-colors z-20"
                    title={notification.lang === 'tr' ? 'Kapat' : 'Close'}
                >
                    <X className="w-4 h-4" />
                </button>
            </motion.div>
        </div>
    );
}
