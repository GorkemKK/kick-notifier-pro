import React from 'react'
import ReactDOM from 'react-dom/client'
import App from './App.tsx'
import NotificationToast from './components/NotificationToast.tsx'
import './index.css'

const searchParams = new URLSearchParams(window.location.search);
const isNotification = searchParams.get('mode') === 'notification';

if (isNotification) {
    document.documentElement.style.backgroundColor = 'transparent';
    document.body.style.backgroundColor = 'transparent';
}

interface ErrorBoundaryState {
    hasError: boolean;
}

class ErrorBoundary extends React.Component<{ children: React.ReactNode }, ErrorBoundaryState> {
    state: ErrorBoundaryState = { hasError: false };

    static getDerivedStateFromError(): ErrorBoundaryState {
        return { hasError: true };
    }

    componentDidCatch(error: unknown) {
        console.error('UI ErrorBoundary caught:', error);
    }

    render() {
        if (this.state.hasError) {
            return (
                <div className="flex h-screen flex-col items-center justify-center bg-[#0B0E0F] text-white p-6 text-center">
                    <h1 className="text-xl font-bold text-[#00E701] mb-2">Bir hata oluştu / Something went wrong</h1>
                    <button
                        onClick={() => window.location.reload()}
                        className="mt-4 px-4 py-2 bg-[#00E701] text-black font-bold rounded-lg hover:bg-[#00E701]/90"
                    >
                        Yeniden Yükle / Reload
                    </button>
                </div>
            );
        }
        return this.props.children;
    }
}

ReactDOM.createRoot(document.getElementById('root')!).render(
    <React.StrictMode>
        <ErrorBoundary>
            {isNotification ? <NotificationToast /> : <App />}
        </ErrorBoundary>
    </React.StrictMode>,
)
