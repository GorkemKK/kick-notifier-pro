import React, { useState, useEffect, useCallback, useMemo, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { motion, AnimatePresence } from 'framer-motion';
import { Plus, Trash2, Settings, Users, MonitorPlay, Wifi, RefreshCw, X, ExternalLink, ChevronDown, Bell, BellOff } from 'lucide-react';
import { t, Language } from './locales';
import { cn } from './utils/cn';
import SettingsModal, { Settings as AppSettings } from './components/SettingsModal';

interface Streamer {
    slug: string;
    username: string;
    profile_pic: string;
    is_live: boolean;
    viewers: number;
    title: string;
    category: string;
    followers?: number;
    is_verified?: boolean;
    is_muted?: boolean;
}

interface SearchSuggestion {
    slug: string;
    username: string;
    profile_pic: string;
}

interface StreamerCardProps {
    streamer: Streamer;
    lang: Language;
    t: typeof t;
    handleOpenStream: (slug: string) => void;
    handleToggleMute: (slug: string) => void;
    isConfirmingDelete: boolean;
    setStreamerToDelete: (slug: string | null) => void;
    handleRemove: (slug: string) => void;
}

const fallbackAvatar = (name: string) =>
    `https://ui-avatars.com/api/?name=${encodeURIComponent(name || 'K')}&background=14171A&color=00E701`;

const StreamerCard = React.memo(({
    streamer,
    lang,
    t,
    handleOpenStream,
    handleToggleMute,
    isConfirmingDelete,
    setStreamerToDelete,
    handleRemove
}: StreamerCardProps) => {
    return (
        <motion.div
            layout
            initial={{ opacity: 0, scale: 0.9 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.9 }}
            whileHover={{ y: -4, transition: { duration: 0.2 } }}
            className={cn(
                "group relative overflow-hidden rounded-2xl border transition-all duration-300",
                streamer.is_live
                    ? "bg-[#14171A] border-[#00E701]/30 shadow-[0_0_30px_-10px_rgba(0,231,1,0.2)] hover:border-[#00E701] hover:shadow-[0_0_40px_-5px_rgba(0,231,1,0.3)]"
                    : "bg-[#14171A]/50 border-white/5 hover:border-white/10 opacity-70 hover:opacity-100"
            )}
        >
            <div className="h-28 bg-gradient-to-br from-gray-800 to-black relative">
                {streamer.is_live && (
                    <div className="absolute inset-0 bg-[#00E701]/5" />
                )}

                {streamer.is_live && (
                    <div className="absolute top-3 right-3 flex items-center gap-1.5 bg-[#00E701] text-black text-[10px] font-bold px-2 py-1 rounded-md shadow-lg shadow-[#00E701]/20 z-10">
                        <span className="w-1.5 h-1.5 bg-black rounded-full animate-pulse" />
                        {t(lang, 'liveBadge')}
                    </div>
                )}

                <div className="absolute top-3 left-3 flex gap-2 opacity-0 group-hover:opacity-100 transition-all z-20">
                    <button
                        onClick={(e) => { e.stopPropagation(); handleOpenStream(streamer.slug); }}
                        className="p-1.5 bg-black/80 hover:bg-[#00E701] hover:text-black text-white rounded-md transition-all backdrop-blur-sm"
                        title={lang === 'tr' ? "Yayına Git" : "Go to Stream"}
                    >
                        <ExternalLink className="w-3.5 h-3.5" />
                    </button>
                    <button
                        onClick={(e) => { e.stopPropagation(); handleToggleMute(streamer.slug); }}
                        className={cn("p-1.5 bg-black/80 text-white rounded-md transition-all backdrop-blur-sm", streamer.is_muted ? "hover:bg-yellow-500 hover:text-black" : "hover:bg-blue-500")}
                        title={streamer.is_muted ? (lang === 'tr' ? "Bildirimleri Aç" : "Unmute") : (lang === 'tr' ? "Sustur" : "Mute")}
                    >
                        {streamer.is_muted ? <BellOff className="w-3.5 h-3.5" /> : <Bell className="w-3.5 h-3.5" />}
                    </button>
                    <button
                        onClick={(e) => { e.stopPropagation(); setStreamerToDelete(streamer.slug); }}
                        className="p-1.5 bg-black/80 hover:bg-red-500 text-white rounded-md transition-all backdrop-blur-sm"
                        title={lang === 'tr' ? "Listeden Çıkar" : "Remove from List"}
                    >
                        <Trash2 className="w-3.5 h-3.5" />
                    </button>
                </div>
            </div>

            <div className="px-5 pb-5 pt-0 relative">
                <div className="flex justify-between items-end -mt-8 mb-3">
                    <img
                        src={streamer.profile_pic || fallbackAvatar(streamer.username)}
                        alt={streamer.username}
                        loading="lazy"
                        decoding="async"
                        onError={(e) => {
                            e.currentTarget.onerror = null;
                            e.currentTarget.src = fallbackAvatar(streamer.username);
                        }}
                        className={cn(
                            "w-16 h-16 rounded-2xl border-4 object-cover shadow-2xl bg-[#0B0E0F]",
                            streamer.is_live
                                ? "border-[#14171A] outline outline-2 outline-[#00E701]"
                                : "border-[#14171A] grayscale group-hover:grayscale-0 transition-all"
                        )}
                    />
                    {streamer.is_live && (
                        <div className="text-right mb-1">
                            <div className="text-[#00E701] font-bold text-lg tabular-nums tracking-tight">
                                {(streamer.viewers ?? 0).toLocaleString()}
                            </div>
                            <div className="text-xs text-gray-500 font-medium">{t(lang, 'liveViewers')}</div>
                        </div>
                    )}
                </div>

                <div className="flex items-center gap-1.5">
                    <h3 className="text-lg font-bold text-white truncate">{streamer.username}</h3>
                    {streamer.is_verified && (
                        <div title={lang === 'tr' ? 'Onaylı Kanal' : 'Verified Channel'} className="bg-[#00E701] rounded-full p-0.5 flex items-center justify-center shrink-0 shadow-[0_0_8px_rgba(0,231,1,0.5)]">
                            <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="black" strokeWidth="4" strokeLinecap="round" strokeLinejoin="round"><polyline points="20 6 9 17 4 12"></polyline></svg>
                        </div>
                    )}
                    {streamer.is_muted && (
                        <span className="ml-auto text-[10px] px-1.5 py-0.5 rounded bg-yellow-500/15 text-yellow-400 font-medium shrink-0">
                            {lang === 'tr' ? 'Sessiz' : 'Muted'}
                        </span>
                    )}
                </div>
                <div className="flex items-center gap-2 mb-4">
                    <p className="text-sm text-gray-400 truncate">{streamer.category || t(lang, 'justChatting')}</p>
                    {streamer.followers !== undefined && (
                        <>
                            <span className="text-gray-600 text-xs">•</span>
                            <p className="text-xs text-gray-400 font-medium whitespace-nowrap">
                                {(streamer.followers ?? 0).toLocaleString()} {lang === 'tr' ? 'Takipçi' : 'Followers'}
                            </p>
                        </>
                    )}
                </div>

                {streamer.is_live ? (
                    <div className="bg-[#0B0E0F] rounded-lg p-3 border border-white/5">
                        <p className="text-xs text-gray-300 line-clamp-2 leading-relaxed">
                            {streamer.title || streamer.category || t(lang, 'justChatting')}
                        </p>
                    </div>
                ) : (
                    <div className="h-10 flex items-center text-xs text-gray-600 italic">
                        {t(lang, 'offline')}
                    </div>
                )}
            </div>

            <AnimatePresence>
                {isConfirmingDelete && (
                    <motion.div
                        initial={{ opacity: 0 }}
                        animate={{ opacity: 1 }}
                        exit={{ opacity: 0 }}
                        className="absolute inset-0 bg-[#1A1D20]/95 backdrop-blur-md z-50 flex flex-col items-center justify-center p-6 text-center"
                    >
                        <Trash2 className="w-10 h-10 text-red-500 mb-3" />
                        <h4 className="text-white font-bold mb-1">{streamer.username}</h4>
                        <p className="text-sm text-gray-400 mb-6">{t(lang, 'deletePrompt')}</p>
                        <div className="flex gap-3 w-full">
                            <button
                                onClick={() => setStreamerToDelete(null)}
                                className="flex-1 px-4 py-2 bg-white/5 hover:bg-white/10 text-white rounded-lg transition-colors text-sm font-medium border border-white/10"
                            >
                                {t(lang, 'cancel')}
                            </button>
                            <button
                                onClick={() => handleRemove(streamer.slug)}
                                className="flex-1 px-4 py-2 bg-red-500/10 hover:bg-red-500 text-red-500 hover:text-white rounded-lg transition-colors text-sm font-medium border border-red-500/20"
                            >
                                {t(lang, 'delete')}
                            </button>
                        </div>
                    </motion.div>
                )}
            </AnimatePresence>
        </motion.div>
    );
});

export default function App() {
    const [streamers, setStreamers] = useState<Streamer[]>([]);
    const [newSlug, setNewSlug] = useState('');
    const [loading, setLoading] = useState(false);
    const [adding, setAdding] = useState(false);
    const [settingsOpen, setSettingsOpen] = useState(false);
    const [activeTab, setActiveTab] = useState<'live' | 'all'>('live');
    const [error, setError] = useState<string | null>(null);
    const [streamerToDelete, setStreamerToDelete] = useState<string | null>(null);
    const [lang, setLang] = useState<Language>('tr');
    const [sortBy, setSortBy] = useState<'default' | 'viewers_desc' | 'viewers_asc' | 'followers_desc'>('default');
    const [sortOpen, setSortOpen] = useState(false);

    const [searchSuggestions, setSearchSuggestions] = useState<SearchSuggestion[]>([]);
    const [isSearching, setIsSearching] = useState(false);
    const [showSuggestions, setShowSuggestions] = useState(false);

    const searchReqIdRef = useRef(0);
    const errorTimerRef = useRef<number | null>(null);
    const sortDropdownRef = useRef<HTMLDivElement>(null);

    const showError = useCallback((msg: string) => {
        setError(msg);
        if (errorTimerRef.current !== null) window.clearTimeout(errorTimerRef.current);
        errorTimerRef.current = window.setTimeout(() => setError(null), 3500);
    }, []);

    useEffect(() => {
        return () => {
            if (errorTimerRef.current !== null) window.clearTimeout(errorTimerRef.current);
        };
    }, []);

    const sortOptions = [
        { id: 'default', label: lang === 'tr' ? 'Eklenme Sırası' : 'Default Sort' },
        { id: 'viewers_desc', label: lang === 'tr' ? 'En Çok İzlenen' : 'Most Viewers' },
        { id: 'viewers_asc', label: lang === 'tr' ? 'En Az İzlenen' : 'Least Viewers' },
        { id: 'followers_desc', label: lang === 'tr' ? 'En Çok Takipçi' : 'Most Followers' }
    ];

    useEffect(() => {
        if (!sortOpen) return;
        const onClick = (e: MouseEvent) => {
            if (sortDropdownRef.current && !sortDropdownRef.current.contains(e.target as Node)) {
                setSortOpen(false);
            }
        };
        const onKey = (e: KeyboardEvent) => {
            if (e.key === 'Escape') setSortOpen(false);
        };
        document.addEventListener('mousedown', onClick);
        document.addEventListener('keydown', onKey);
        return () => {
            document.removeEventListener('mousedown', onClick);
            document.removeEventListener('keydown', onKey);
        };
    }, [sortOpen]);

    const handleOpenStream = useCallback((slug: string) => {
        invoke('open_external', { url: `https://kick.com/${slug}` }).catch(console.error);
    }, []);

    // Initial load + subscribe to Rust background poller events
    useEffect(() => {
        let cancelled = false;
        let unlistenFn: (() => void) | null = null;

        invoke<AppSettings>('get_settings')
            .then((s) => { if (!cancelled && s?.language) setLang(s.language); })
            .catch(console.error);

        invoke<Streamer[]>('get_streamers')
            .then((list) => { if (!cancelled) setStreamers(list); })
            .catch(console.error);

        listen<Streamer[]>('streamers-updated', (event) => {
            if (!cancelled && Array.isArray(event.payload)) {
                setStreamers(event.payload);
            }
        }).then((fn) => {
            if (cancelled) fn();
            else unlistenFn = fn;
        }).catch(console.error);

        return () => {
            cancelled = true;
            unlistenFn?.();
        };
    }, []);

    // Debounced search with request-id cancellation guard
    useEffect(() => {
        const query = newSlug.trim();
        if (query.length < 2) {
            searchReqIdRef.current += 1;
            setSearchSuggestions([]);
            setShowSuggestions(false);
            setIsSearching(false);
            return;
        }

        const reqId = ++searchReqIdRef.current;
        const timer = window.setTimeout(async () => {
            setIsSearching(true);
            try {
                const results = await invoke<SearchSuggestion[]>('search_streamers', { query });
                if (reqId !== searchReqIdRef.current) return;
                setSearchSuggestions(results || []);
                setShowSuggestions(true);
            } catch (err) {
                console.error(err);
                if (reqId === searchReqIdRef.current) {
                    setSearchSuggestions([]);
                }
            } finally {
                if (reqId === searchReqIdRef.current) setIsSearching(false);
            }
        }, 400);

        return () => window.clearTimeout(timer);
    }, [newSlug]);

    const handleRefresh = async () => {
        if (loading) return;
        setLoading(true);
        try {
            const updated = await invoke<Streamer[]>('refresh_now');
            setStreamers(updated);
        } catch (err) {
            console.error('Failed to refresh streamers', err);
        } finally {
            setLoading(false);
        }
    };

    const executeAddStreamer = async (rawSlug: string, isMuted: boolean = false) => {
        const targetSlug = rawSlug.trim();
        if (!targetSlug) return;

        const isAlreadyAdded = streamers.some(s =>
            s.slug.toLowerCase() === targetSlug.toLowerCase() ||
            s.username.toLowerCase() === targetSlug.toLowerCase()
        );

        if (isAlreadyAdded) {
            showError(lang === 'tr' ? 'Bu yayıncı zaten listenizde ekli!' : 'This streamer is already in your list!');
            return;
        }

        setAdding(true);
        setError(null);
        setShowSuggestions(false);
        try {
            const addedInfo = await invoke<Streamer>('add_streamer', { slug: targetSlug, isMuted });
            setNewSlug('');
            setSearchSuggestions([]);
            setStreamers(prev => prev.some(s => s.slug.toLowerCase() === addedInfo.slug.toLowerCase()) ? prev : [...prev, addedInfo]);
        } catch (err) {
            console.error('Failed to add streamer', err);
            showError(lang === 'tr' ? 'Yayıncı bulunamadı!' : 'Streamer not found!');
        } finally {
            setAdding(false);
        }
    };

    const handleAddStreamer = async (e: React.FormEvent) => {
        e.preventDefault();
        await executeAddStreamer(newSlug);
    };

    const handleToggleMute = useCallback(async (slug: string) => {
        try {
            const updated = await invoke<Streamer[]>('toggle_mute', { slug });
            setStreamers(updated);
        } catch (err) {
            console.error('Failed to toggle mute', err);
        }
    }, []);

    const handleRemove = useCallback(async (slug: string) => {
        setStreamerToDelete(null);
        try {
            const updated = await invoke<Streamer[]>('remove_streamer', { slug });
            setStreamers(updated);
        } catch (err) {
            console.error('Failed to remove streamer', err);
        }
    }, []);

    const filteredStreamers = useMemo(() => [...(activeTab === 'live'
        ? streamers.filter(s => s.is_live)
        : streamers)].sort((a, b) => {
            if (sortBy === 'viewers_desc' || sortBy === 'viewers_asc') {
                if (a.is_live && !b.is_live) return -1;
                if (!a.is_live && b.is_live) return 1;
            }

            if (sortBy === 'viewers_desc') return (b.viewers ?? 0) - (a.viewers ?? 0);
            if (sortBy === 'viewers_asc') return (a.viewers ?? 0) - (b.viewers ?? 0);
            if (sortBy === 'followers_desc') return (b.followers ?? 0) - (a.followers ?? 0);
            return 0;
        }), [streamers, activeTab, sortBy]);

    const appWindow = getCurrentWindow();

    return (
        <div className="flex h-screen bg-[#0B0E0F] text-white overflow-hidden selection:bg-[#00E701] selection:text-black font-sans">
            <SettingsModal
                isOpen={settingsOpen}
                onClose={() => setSettingsOpen(false)}
                onSettingsChanged={(s) => setLang(s.language)}
            />

            {/* Sidebar */}
            <div className="w-64 bg-[#14171A] border-r border-white/5 flex flex-col pt-8 pb-4">
                <div className="px-6 mb-8" data-tauri-drag-region>
                    <h1 className="text-2xl font-bold tracking-tighter text-[#00E701] flex items-center gap-2 pointer-events-none">
                        <MonitorPlay className="w-8 h-8" />
                        KICK<span className="text-white">PRO</span>
                    </h1>
                </div>

                <nav className="flex-1 px-4 space-y-1">
                    <button
                        onClick={() => setActiveTab('live')}
                        className={cn(
                            "w-full flex items-center gap-3 px-4 py-3 rounded-xl transition-all font-medium text-sm",
                            activeTab === 'live'
                                ? "bg-[#00E701]/10 text-[#00E701]"
                                : "text-gray-400 hover:bg-white/5 hover:text-white"
                        )}
                    >
                        <div className="relative">
                            <Wifi className="w-5 h-5" />
                            <span className="absolute -top-1 -right-1 w-2 h-2 bg-red-500 rounded-full animate-pulse" />
                        </div>
                        {t(lang, 'liveStreamers')}
                        <span className="ml-auto text-xs bg-[#00E701]/20 px-2 py-0.5 rounded text-[#00E701]">
                            {streamers.filter(s => s.is_live).length}
                        </span>
                    </button>

                    <button
                        onClick={() => setActiveTab('all')}
                        className={cn(
                            "w-full flex items-center gap-3 px-4 py-3 rounded-xl transition-all font-medium text-sm",
                            activeTab === 'all'
                                ? "bg-white/10 text-white"
                                : "text-gray-400 hover:bg-white/5 hover:text-white"
                        )}
                    >
                        <Users className="w-5 h-5" />
                        {t(lang, 'allStreamers')}
                        <span className="ml-auto text-xs bg-white/10 px-2 py-0.5 rounded text-gray-300">
                            {streamers.length}
                        </span>
                    </button>
                </nav>

                <div className="px-4 mt-auto">
                    <form onSubmit={handleAddStreamer} className="mb-3 relative">
                        <div className="relative group">
                            <input
                                type="text"
                                value={newSlug}
                                onChange={(e) => { setNewSlug(e.target.value); setError(null); }}
                                onFocus={() => { if (searchSuggestions.length > 0) setShowSuggestions(true); }}
                                onBlur={() => setShowSuggestions(false)}
                                placeholder={t(lang, 'addPlaceholder')}
                                className={cn(
                                    "w-full bg-[#0B0E0F] border rounded-lg py-2.5 pl-3 pr-10 text-sm focus:outline-none transition-all placeholder:text-gray-600",
                                    error
                                        ? "border-red-500/50 focus:border-red-500 animate-shake"
                                        : "border-white/10 focus:border-[#00E701]"
                                )}
                            />
                            <button
                                disabled={adding || !newSlug.trim()}
                                type="submit"
                                className="absolute right-2 top-1/2 -translate-y-1/2 p-1 text-[#00E701] hover:bg-[#00E701]/10 rounded transition-colors disabled:opacity-50"
                            >
                                {adding || isSearching ? <div className="w-4 h-4 border-2 border-[#00E701] border-t-transparent rounded-full animate-spin" /> : <Plus className="w-4 h-4" />}
                            </button>
                        </div>

                        <AnimatePresence>
                            {showSuggestions && searchSuggestions.length > 0 && (
                                <motion.div
                                    initial={{ opacity: 0, y: -5 }}
                                    animate={{ opacity: 1, y: 0 }}
                                    exit={{ opacity: 0, y: -5 }}
                                    className="absolute bottom-full left-0 right-0 mb-2 bg-[#1A1D20] border border-white/10 rounded-xl shadow-2xl overflow-hidden z-[100] max-h-48 overflow-y-auto custom-scrollbar"
                                >
                                    {searchSuggestions.map((s) => (
                                        <div
                                            key={s.slug}
                                            onMouseDown={(e) => {
                                                e.preventDefault();
                                                setNewSlug(s.slug);
                                                setShowSuggestions(false);
                                                executeAddStreamer(s.slug);
                                            }}
                                            className="flex items-center gap-3 p-3 hover:bg-white/5 cursor-pointer transition-colors border-b border-white/5 last:border-0"
                                        >
                                            <img
                                                src={s.profile_pic || fallbackAvatar(s.username)}
                                                onError={(e) => {
                                                    e.currentTarget.onerror = null;
                                                    e.currentTarget.src = fallbackAvatar(s.username);
                                                }}
                                                className="w-8 h-8 rounded-full bg-black object-cover"
                                            />
                                            <div className="flex flex-col flex-1 min-w-0">
                                                <span className="text-white font-bold truncate">{s.username}</span>
                                                <span className="text-xs text-gray-500 truncate">kick.com/{s.slug}</span>
                                            </div>
                                        </div>
                                    ))}
                                </motion.div>
                            )}
                        </AnimatePresence>
                        {error && (
                            <motion.div
                                initial={{ opacity: 0, y: -4 }}
                                animate={{ opacity: 1, y: 0 }}
                                className="mt-1.5 pl-1 text-xs text-red-400 font-medium"
                            >
                                {error}
                            </motion.div>
                        )}
                    </form>

                    <button
                        onClick={() => setSettingsOpen(true)}
                        className="flex items-center gap-3 px-4 py-3 text-gray-500 hover:text-white transition-colors text-sm font-medium w-full rounded-xl hover:bg-white/5"
                    >
                        <Settings className="w-5 h-5" />
                        {t(lang, 'settings')}
                    </button>
                </div>
            </div>

            {/* Main content */}
            <div className="flex-1 overflow-y-auto p-8 relative">
                {/* Custom drag titlebar */}
                <div
                    data-tauri-drag-region
                    className="fixed top-0 left-0 w-full h-10 z-50 flex justify-end items-center pr-2"
                >
                    <div className="flex gap-2">
                        <button
                            onClick={() => appWindow.minimize().catch(console.error)}
                            className="p-2 hover:bg-white/10 rounded-lg text-gray-400 hover:text-white transition-colors"
                            title={lang === 'tr' ? 'Küçült' : 'Minimize'}
                        >
                            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round"><line x1="5" y1="12" x2="19" y2="12"></line></svg>
                        </button>
                        <button
                            onClick={() => appWindow.close().catch(console.error)}
                            className="p-2 hover:bg-red-500/20 hover:text-red-500 rounded-lg text-gray-400 transition-colors"
                            title={lang === 'tr' ? 'Sistem Tepsisine Kapat' : 'Close to Tray'}
                        >
                            <X className="w-4 h-4" />
                        </button>
                    </div>
                </div>

                <header className="flex items-center justify-between mb-8 mt-4 pt-4">
                    <div className="flex items-center gap-4">
                        <h2 className="text-2xl font-bold text-white">
                            {activeTab === 'live' ? t(lang, 'liveStreamers') : t(lang, 'allStreamers')}
                        </h2>

                        <div className="relative" ref={sortDropdownRef}>
                            <button
                                onClick={() => setSortOpen(!sortOpen)}
                                className="flex items-center gap-2 bg-white/5 hover:bg-white/10 border border-white/10 backdrop-blur-md text-white text-sm rounded-xl px-4 py-2 transition-all"
                            >
                                {sortOptions.find(o => o.id === sortBy)?.label}
                                <ChevronDown className={cn("w-4 h-4 transition-transform", sortOpen && "rotate-180")} />
                            </button>
                            <AnimatePresence>
                                {sortOpen && (
                                    <motion.div
                                        initial={{ opacity: 0, y: 10, scale: 0.95 }}
                                        animate={{ opacity: 1, y: 0, scale: 1 }}
                                        exit={{ opacity: 0, y: 10, scale: 0.95 }}
                                        className="absolute right-0 mt-2 w-48 bg-[#0B0E0F]/90 backdrop-blur-xl border border-white/10 rounded-xl overflow-hidden shadow-[0_8px_30px_rgb(0,0,0,0.5)] z-50"
                                    >
                                        {sortOptions.map((opt) => (
                                            <button
                                                key={opt.id}
                                                onClick={() => { setSortBy(opt.id as typeof sortBy); setSortOpen(false); }}
                                                className={cn(
                                                    "w-full text-left px-4 py-2.5 text-sm transition-colors",
                                                    sortBy === opt.id
                                                        ? "bg-[#00E701]/20 text-[#00E701] font-medium"
                                                        : "text-gray-300 hover:bg-white/10 hover:text-white"
                                                )}
                                            >
                                                {opt.label}
                                            </button>
                                        ))}
                                    </motion.div>
                                )}
                            </AnimatePresence>
                        </div>
                    </div>
                    <button
                        onClick={handleRefresh}
                        disabled={loading}
                        className="p-2 hover:bg-white/5 rounded-full transition-colors group disabled:opacity-60"
                        title={loading ? t(lang, 'refreshing') : (lang === 'tr' ? 'Yenile' : 'Refresh')}
                    >
                        <RefreshCw className={cn("w-5 h-5 text-gray-500 group-hover:text-white transition-all", loading && "animate-spin text-[#00E701]")} />
                    </button>
                </header>

                <motion.div layout className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-6">
                    <AnimatePresence mode='popLayout'>
                        {filteredStreamers.map((streamer) => (
                            <StreamerCard
                                key={streamer.slug}
                                streamer={streamer}
                                lang={lang}
                                t={t}
                                handleOpenStream={handleOpenStream}
                                handleToggleMute={handleToggleMute}
                                isConfirmingDelete={streamerToDelete === streamer.slug}
                                setStreamerToDelete={setStreamerToDelete}
                                handleRemove={handleRemove}
                            />
                        ))}
                    </AnimatePresence>
                </motion.div>

                {filteredStreamers.length === 0 && !loading && (
                    <div className="text-center mt-20 opacity-50">
                        <div className="w-48 h-48 bg-white/5 rounded-full mx-auto flex items-center justify-center">
                            <Users className="w-16 h-16 text-gray-600" />
                        </div>
                        <p className="text-xl text-gray-500 mt-4">{t(lang, 'noStreamers')}</p>
                        <p className="text-sm text-gray-600">{t(lang, 'noStreamersDesc')}</p>
                    </div>
                )}
            </div>
        </div>
    );
}
