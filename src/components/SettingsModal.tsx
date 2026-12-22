import { useState, useEffect, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { X, Globe, Play, ChevronDown, RefreshCw, Download } from 'lucide-react';
import { motion, AnimatePresence } from 'framer-motion';
import { t, Language } from '../locales';
import { cn } from '../utils/cn';

interface SettingsModalProps {
    isOpen: boolean;
    onClose: () => void;
    onSettingsChanged?: (settings: Settings) => void;
}

export interface Settings {
    notificationsEnabled: boolean;
    soundEnabled: boolean;
    startAtLogin: boolean;
    checkInterval: number;
    language: Language;
    notificationStyle?: 'transient' | 'persistent';
    notificationSound?: string;
    mutedHistory?: string[];
}

interface UpdateInfo {
    current_version: string;
    latest_version: string;
    update_available: boolean;
    release_url: string;
    asset_name: string | null;
    download_url: string | null;
    asset_size: number;
    notes: string;
}

interface DownloadProgress {
    percent: number;
    downloaded_bytes: number;
    total_bytes: number;
}

type UpdatePhase = 'idle' | 'checking' | 'available' | 'downloading' | 'ready' | 'uptodate' | 'error';

export default function SettingsModal({ isOpen, onClose, onSettingsChanged }: SettingsModalProps) {
    const [soundDropdownOpen, setSoundDropdownOpen] = useState(false);
    const [loaded, setLoaded] = useState(false);
    const [intervalDraft, setIntervalDraft] = useState('2');
    const [settings, setSettings] = useState<Settings>({
        notificationsEnabled: true,
        soundEnabled: true,
        startAtLogin: false,
        checkInterval: 2,
        language: 'tr',
        notificationStyle: 'transient',
        notificationSound: '1.mp3',
        mutedHistory: []
    });

    const [updatePhase, setUpdatePhase] = useState<UpdatePhase>('idle');
    const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
    const [updateProgress, setUpdateProgress] = useState<number>(0);
    const [updateMessage, setUpdateMessage] = useState<string | null>(null);

    const dropdownRef = useRef<HTMLDivElement>(null);
    const statusTimerRef = useRef<number | null>(null);

    const clearStatusTimer = () => {
        if (statusTimerRef.current !== null) {
            window.clearTimeout(statusTimerRef.current);
            statusTimerRef.current = null;
        }
    };

    const scheduleIdleReset = (ms: number) => {
        clearStatusTimer();
        statusTimerRef.current = window.setTimeout(() => {
            setUpdatePhase((prev) => (prev === 'uptodate' || prev === 'error' ? 'idle' : prev));
            setUpdateMessage(null);
        }, ms);
    };

    useEffect(() => {
        return () => clearStatusTimer();
    }, []);

    useEffect(() => {
        let cancelled = false;
        let unlistenAvail: (() => void) | null = null;
        let unlistenProg: (() => void) | null = null;

        listen<UpdateInfo>('update-available', (event) => {
            if (cancelled || !event.payload) return;
            setUpdateInfo(event.payload);
            setUpdatePhase((prev) => (prev === 'downloading' || prev === 'ready' ? prev : 'available'));
        }).then((fn) => {
            if (cancelled) fn();
            else unlistenAvail = fn;
        }).catch(console.error);

        listen<DownloadProgress>('update-progress', (event) => {
            if (cancelled || !event.payload) return;
            setUpdateProgress(event.payload.percent ?? 0);
        }).then((fn) => {
            if (cancelled) fn();
            else unlistenProg = fn;
        }).catch(console.error);

        return () => {
            cancelled = true;
            unlistenAvail?.();
            unlistenProg?.();
        };
    }, []);

    useEffect(() => {
        if (!isOpen) {
            setSoundDropdownOpen(false);
            return;
        }
        let cancelled = false;
        setLoaded(false);
        invoke<Settings>('get_settings')
            .then((stored) => {
                if (cancelled || !stored) return;
                const clamped = Math.min(60, Math.max(1, stored.checkInterval || 2));
                setSettings(prev => ({ ...prev, ...stored, checkInterval: clamped }));
                setIntervalDraft(String(clamped));
                setLoaded(true);
            })
            .catch((e) => {
                console.error('Failed to load settings:', e);
                if (!cancelled) setLoaded(true);
            });
        return () => { cancelled = true; };
    }, [isOpen]);

    useEffect(() => {
        if (!soundDropdownOpen) return;
        const handleClickOutside = (e: MouseEvent) => {
            if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
                setSoundDropdownOpen(false);
            }
        };
        const handleEsc = (e: KeyboardEvent) => {
            if (e.key === 'Escape') setSoundDropdownOpen(false);
        };
        document.addEventListener('mousedown', handleClickOutside);
        document.addEventListener('keydown', handleEsc);
        return () => {
            document.removeEventListener('mousedown', handleClickOutside);
            document.removeEventListener('keydown', handleEsc);
        };
    }, [soundDropdownOpen]);

    const saveSettings = async (patch: Partial<Settings>) => {
        if (!loaded) return;
        const next: Settings = { ...settings, ...patch };
        setSettings(next);
        try {
            await invoke('set_settings', { settings: next });
            onSettingsChanged?.(next);
        } catch (e) {
            console.error('Failed to save settings:', e);
        }
    };

    const commitInterval = (raw: string) => {
        const parsed = parseInt(raw, 10);
        const clamped = Number.isNaN(parsed) ? settings.checkInterval : Math.min(60, Math.max(1, parsed));
        setIntervalDraft(String(clamped));
        if (clamped !== settings.checkInterval) {
            saveSettings({ checkInterval: clamped });
        }
    };

    const lang = settings.language;

    const handleCheckUpdates = async () => {
        if (updatePhase === 'checking' || updatePhase === 'downloading') return;
        clearStatusTimer();
        setUpdatePhase('checking');
        setUpdateMessage(null);
        try {
            const info = await invoke<UpdateInfo>('check_for_updates');
            setUpdateInfo(info);
            if (info.update_available) {
                setUpdatePhase('available');
                setUpdateMessage(null);
            } else {
                setUpdatePhase('uptodate');
                setUpdateMessage(lang === 'tr' ? `Uygulama güncel (v${info.current_version}).` : `App is up to date (v${info.current_version}).`);
                scheduleIdleReset(4000);
            }
        } catch (err) {
            console.error('Update check failed:', err);
            setUpdatePhase('error');
            setUpdateMessage(lang === 'tr' ? 'Güncelleme kontrolü başarısız.' : 'Update check failed.');
            scheduleIdleReset(4500);
        }
    };

    const handleDownloadUpdate = async () => {
        if (!updateInfo) return;
        if (!updateInfo.download_url || !updateInfo.asset_name) {
            if (updateInfo.release_url) {
                invoke('open_external', { url: updateInfo.release_url }).catch(console.error);
            }
            return;
        }
        clearStatusTimer();
        setUpdatePhase('downloading');
        setUpdateProgress(0);
        setUpdateMessage(null);
        try {
            await invoke('download_update', {
                downloadUrl: updateInfo.download_url,
                assetName: updateInfo.asset_name,
                assetSize: updateInfo.asset_size || 0,
            });
            setUpdatePhase('ready');
            setUpdateProgress(100);
        } catch (err) {
            console.error('Update download failed:', err);
            setUpdatePhase('error');
            setUpdateProgress(0);
            setUpdateMessage(lang === 'tr' ? 'İndirme başarısız oldu.' : 'Download failed.');
            scheduleIdleReset(4500);
        }
    };

    const handleInstallUpdate = () => {
        invoke('install_update').catch((err) => {
            console.error('Install update failed:', err);
            setUpdatePhase('error');
            setUpdateMessage(lang === 'tr' ? 'Güncelleme başlatılamadı.' : 'Failed to launch update.');
            scheduleIdleReset(4500);
        });
    };

    return (
        <AnimatePresence>
            {isOpen && (
                <div className="fixed inset-0 flex items-center justify-center z-[100]">
                    <motion.div
                        initial={{ opacity: 0 }}
                        animate={{ opacity: 1 }}
                        exit={{ opacity: 0 }}
                        className="absolute inset-0 bg-black/60 backdrop-blur-sm"
                        onClick={onClose}
                    />
                    <motion.div
                        initial={{ opacity: 0, scale: 0.95, y: 20 }}
                        animate={{ opacity: 1, scale: 1, y: 0 }}
                        exit={{ opacity: 0, scale: 0.95, y: 20 }}
                        className="bg-[#14171A]/85 backdrop-blur-xl border border-white/10 rounded-2xl p-4 w-[800px] max-w-[95vw] shadow-2xl relative z-[101] flex flex-col max-h-[90vh]"
                    >
                        <div className="p-4 flex flex-col flex-1 min-h-0">
                            <div className="flex justify-between items-center mb-4 shrink-0">
                                <h2 className="text-xl font-bold text-white">{t(lang, 'settings')}</h2>
                                <button onClick={onClose} className="p-2 hover:bg-white/5 rounded-lg text-gray-400 hover:text-white transition-colors shrink-0">
                                    <X className="w-5 h-5" />
                                </button>
                            </div>

                            <div className={cn("grid grid-cols-2 gap-3 overflow-y-auto pr-2 flex-1 min-h-0 custom-scrollbar", !loaded && "opacity-60 pointer-events-none")}>
                                {/* Language Toggle */}
                                <div className="flex items-center justify-between p-3 bg-white/5 backdrop-blur-md rounded-xl border border-white/5 hover:border-[#00E701]/30 transition-colors group">
                                    <div className="flex items-center gap-3">
                                        <Globe className="w-5 h-5 text-gray-400 group-hover:text-[#00E701] transition-colors" />
                                        <div>
                                            <div className="font-medium text-white group-hover:text-[#00E701] transition-colors">{t(lang, 'language')}</div>
                                            <div className="text-xs text-gray-500">{t(lang, 'languageDesc')}</div>
                                        </div>
                                    </div>
                                    <div className="flex bg-gray-800 rounded-lg p-1">
                                        <button
                                            onClick={() => saveSettings({ language: 'en' })}
                                            className={`px-3 py-1 text-xs font-bold rounded-md transition-all ${settings.language === 'en' ? 'bg-[#00E701] text-black' : 'text-gray-400 hover:text-white'}`}
                                        >
                                            EN
                                        </button>
                                        <button
                                            onClick={() => saveSettings({ language: 'tr' })}
                                            className={`px-3 py-1 text-xs font-bold rounded-md transition-all ${settings.language === 'tr' ? 'bg-[#00E701] text-black' : 'text-gray-400 hover:text-white'}`}
                                        >
                                            TR
                                        </button>
                                    </div>
                                </div>

                                <div className="flex items-center justify-between p-3 bg-white/5 backdrop-blur-md rounded-xl border border-white/5 hover:border-[#00E701]/30 transition-colors group">
                                    <div>
                                        <div className="font-medium text-white group-hover:text-[#00E701] transition-colors">{t(lang, 'notifications')}</div>
                                        <div className="text-xs text-gray-500">{t(lang, 'notificationsDesc')}</div>
                                    </div>
                                    <button
                                        type="button"
                                        role="switch"
                                        aria-checked={settings.notificationsEnabled}
                                        onClick={() => saveSettings({ notificationsEnabled: !settings.notificationsEnabled })}
                                        className={`w-12 h-6 rounded-full relative transition-colors ${settings.notificationsEnabled ? 'bg-[#00E701]' : 'bg-gray-700'}`}
                                    >
                                        <div className={`absolute top-1 left-1 w-4 h-4 rounded-full bg-white transition-transform ${settings.notificationsEnabled ? 'translate-x-6' : 'translate-x-0'}`} />
                                    </button>
                                </div>

                                {settings.notificationsEnabled && (
                                    <div className="flex items-center justify-between p-4 bg-white/5 backdrop-blur-md rounded-xl border border-white/5 hover:border-[#00E701]/30 transition-colors group border-l-2 border-l-[#00E701]/30">
                                        <div className="pr-4">
                                            <div className="font-medium text-white group-hover:text-[#00E701] transition-colors">{t(lang, 'notifStyle')}</div>
                                            <div className="text-xs text-gray-500">{t(lang, 'notifStyleDesc')}</div>
                                        </div>
                                        <div className="flex flex-col gap-1 min-w-[140px]">
                                            <button
                                                onClick={() => saveSettings({ notificationStyle: 'transient' })}
                                                className={`px-3 py-1.5 text-xs font-bold rounded-md transition-all ${settings.notificationStyle !== 'persistent' ? 'bg-[#00E701] text-black' : 'bg-gray-800 text-gray-400 hover:text-white'}`}
                                            >
                                                {t(lang, 'styleTransient')}
                                            </button>
                                            <button
                                                onClick={() => saveSettings({ notificationStyle: 'persistent' })}
                                                className={`px-3 py-1.5 text-xs font-bold rounded-md transition-all ${settings.notificationStyle === 'persistent' ? 'bg-[#00E701] text-black' : 'bg-gray-800 text-gray-400 hover:text-white'}`}
                                            >
                                                {t(lang, 'stylePersistent')}
                                            </button>
                                        </div>
                                    </div>
                                )}

                                <div className="flex items-center justify-between p-3 bg-white/5 backdrop-blur-md rounded-xl border border-white/5 hover:border-[#00E701]/30 transition-colors group">
                                    <div>
                                        <div className="font-medium text-white group-hover:text-[#00E701] transition-colors">{t(lang, 'sound')}</div>
                                        <div className="text-xs text-gray-500">{t(lang, 'soundDesc')}</div>
                                    </div>
                                    <button
                                        type="button"
                                        role="switch"
                                        aria-checked={settings.soundEnabled}
                                        onClick={() => saveSettings({ soundEnabled: !settings.soundEnabled })}
                                        className={`w-12 h-6 rounded-full relative transition-colors ${settings.soundEnabled ? 'bg-[#00E701]' : 'bg-gray-700'}`}
                                    >
                                        <div className={`absolute top-1 left-1 w-4 h-4 rounded-full bg-white transition-transform ${settings.soundEnabled ? 'translate-x-6' : 'translate-x-0'}`} />
                                    </button>
                                </div>

                                {settings.soundEnabled && (
                                    <div className={cn("flex items-center justify-between p-4 bg-white/5 backdrop-blur-md rounded-xl border border-white/5 group border-l-2 border-l-[#00E701]/30", soundDropdownOpen ? "relative z-50" : "")}>
                                        <div className="pr-4">
                                            <div className="font-medium text-white group-hover:text-[#00E701] transition-colors">{t(lang, 'notifSound')}</div>
                                            <div className="text-xs text-gray-500">{t(lang, 'notifSoundDesc')}</div>
                                        </div>
                                        <div className="flex items-center gap-2">
                                            <div className="relative" ref={dropdownRef}>
                                                <button
                                                    onClick={() => setSoundDropdownOpen(!soundDropdownOpen)}
                                                    className="flex items-center gap-2 bg-white/10 hover:bg-white/20 border border-white/10 text-white text-xs rounded-md px-2 py-1.5 transition-all outline-none"
                                                >
                                                    {`${lang === 'tr' ? 'Ses' : 'Sound'} ${settings.notificationSound ? settings.notificationSound.replace('.mp3', '') : '1'}`}
                                                    <ChevronDown className={cn("w-3 h-3 transition-transform", soundDropdownOpen && "rotate-180")} />
                                                </button>
                                                <AnimatePresence>
                                                    {soundDropdownOpen && (
                                                        <motion.div
                                                            initial={{ opacity: 0, y: -5, scale: 0.95 }}
                                                            animate={{ opacity: 1, y: 0, scale: 1 }}
                                                            exit={{ opacity: 0, y: -5, scale: 0.95 }}
                                                            className="absolute right-0 top-full mt-1 w-32 bg-[#1A1D20]/95 backdrop-blur-xl border border-white/10 rounded-lg overflow-hidden shadow-[0_8px_30px_rgb(0,0,0,0.5)] z-[999]"
                                                        >
                                                            <div className="max-h-48 overflow-y-auto custom-scrollbar flex flex-col py-1">
                                                                {Array.from({ length: 10 }).map((_, i) => {
                                                                    const sf = `${i + 1}.mp3`;
                                                                    return (
                                                                        <button
                                                                            key={i}
                                                                            onClick={() => {
                                                                                saveSettings({ notificationSound: sf });
                                                                                setSoundDropdownOpen(false);
                                                                                invoke('play_sound', { soundFile: sf }).catch(console.error);
                                                                            }}
                                                                            className={cn(
                                                                                "px-3 py-1.5 text-xs text-left transition-colors hover:bg-white/10",
                                                                                settings.notificationSound === sf ? "text-[#00E701] font-bold bg-white/5" : "text-gray-300"
                                                                            )}
                                                                        >
                                                                            {lang === 'tr' ? `Ses ${i + 1}` : `Sound ${i + 1}`}
                                                                        </button>
                                                                    );
                                                                })}
                                                            </div>
                                                        </motion.div>
                                                    )}
                                                </AnimatePresence>
                                            </div>
                                            <button
                                                onClick={() => invoke('play_sound', { soundFile: settings.notificationSound || '1.mp3' }).catch(console.error)}
                                                className="p-1.5 bg-[#00E701]/10 text-[#00E701] hover:bg-[#00E701] hover:text-black rounded-md transition-colors flex items-center gap-1"
                                                title={t(lang, 'testSound')}
                                            >
                                                <Play className="w-4 h-4 fill-current" />
                                            </button>
                                        </div>
                                    </div>
                                )}

                                <div className="flex items-center justify-between p-3 bg-white/5 backdrop-blur-md rounded-xl border border-white/5 hover:border-[#00E701]/30 transition-colors group">
                                    <div>
                                        <div className="font-medium text-white group-hover:text-[#00E701] transition-colors">{t(lang, 'startup')}</div>
                                        <div className="text-xs text-gray-500">{t(lang, 'startupDesc')}</div>
                                    </div>
                                    <button
                                        type="button"
                                        role="switch"
                                        aria-checked={settings.startAtLogin}
                                        onClick={() => saveSettings({ startAtLogin: !settings.startAtLogin })}
                                        className={`w-12 h-6 rounded-full relative transition-colors ${settings.startAtLogin ? 'bg-[#00E701]' : 'bg-gray-700'}`}
                                    >
                                        <div className={`absolute top-1 left-1 w-4 h-4 rounded-full bg-white transition-transform ${settings.startAtLogin ? 'translate-x-6' : 'translate-x-0'}`} />
                                    </button>
                                </div>

                                {/* Check Interval */}
                                <div className="col-span-2 flex items-center justify-between p-3 bg-white/5 backdrop-blur-md rounded-xl border border-white/5 hover:border-[#00E701]/30 transition-colors group">
                                    <div>
                                        <div className="font-medium text-white group-hover:text-[#00E701] transition-colors">{t(lang, 'checkInterval')}</div>
                                        <div className="text-xs text-gray-500">{t(lang, 'checkIntervalDesc')}</div>
                                    </div>
                                    <div className="flex items-center gap-3">
                                        <input
                                            type="number"
                                            min="1"
                                            max="60"
                                            value={intervalDraft}
                                            onChange={(e) => setIntervalDraft(e.target.value)}
                                            onBlur={() => commitInterval(intervalDraft)}
                                            onKeyDown={(e) => { if (e.key === 'Enter') commitInterval(intervalDraft); }}
                                            className="w-16 px-3 py-1.5 bg-black/50 border border-white/10 rounded-lg text-white text-center focus:outline-none focus:border-[#00E701]/50 transition-colors"
                                        />
                                        <span className="text-sm font-medium text-[#00E701]">{t(lang, 'minutes')}</span>
                                    </div>
                                </div>
                            </div>

                            {/* Auto-updater section */}
                            <div className="mt-4 flex flex-col gap-2 pt-4 border-t border-white/5 shrink-0">
                                {updatePhase === 'ready' ? (
                                    <button
                                        onClick={handleInstallUpdate}
                                        className="w-full p-3 bg-[#00E701] hover:bg-[#00E701]/90 text-black rounded-xl transition-colors text-sm font-bold flex items-center justify-center gap-2 animate-pulse"
                                    >
                                        {lang === 'tr' ? 'Güncelle ve Yeniden Başlat' : 'Update & Restart'}
                                    </button>
                                ) : updatePhase === 'available' && updateInfo ? (
                                    <button
                                        onClick={handleDownloadUpdate}
                                        className="w-full p-3 bg-[#00E701] hover:bg-[#00E701]/90 text-black rounded-xl transition-colors text-sm font-bold flex items-center justify-center gap-2"
                                    >
                                        <Download className="w-4 h-4" />
                                        {lang === 'tr'
                                            ? `v${updateInfo.latest_version} İndir`
                                            : `Download v${updateInfo.latest_version}`}
                                    </button>
                                ) : (
                                    <button
                                        onClick={handleCheckUpdates}
                                        disabled={updatePhase === 'checking' || updatePhase === 'downloading'}
                                        className="w-full p-3 bg-white/5 hover:bg-white/10 disabled:opacity-60 text-gray-300 hover:text-white rounded-xl transition-colors text-sm font-medium flex items-center justify-center gap-2"
                                    >
                                        <RefreshCw className={cn("w-4 h-4", (updatePhase === 'checking' || updatePhase === 'downloading') && "animate-spin text-[#00E701]")} />
                                        {updatePhase === 'checking'
                                            ? (lang === 'tr' ? 'Kontrol ediliyor...' : 'Checking for updates...')
                                            : updatePhase === 'downloading'
                                                ? (lang === 'tr' ? `İndiriliyor... %${updateProgress}` : `Downloading... ${updateProgress}%`)
                                                : (updateMessage || (lang === 'tr' ? 'Güncellemeleri Kontrol Et' : 'Check for Updates'))}
                                    </button>
                                )}

                                {updatePhase === 'downloading' && (
                                    <div className="h-1.5 w-full bg-white/10 rounded-full overflow-hidden">
                                        <div
                                            className="h-full bg-[#00E701] transition-all duration-200"
                                            style={{ width: `${updateProgress}%` }}
                                        />
                                    </div>
                                )}
                            </div>

                            <div className="mt-4 text-center text-xs text-gray-500 shrink-0">
                                Kick Notifier v2.0.0 (Tauri + Rust)
                            </div>
                        </div>
                    </motion.div>
                </div>
            )}
        </AnimatePresence>
    );
}
