#!/bin/bash

# Secure Messaging App - Development Startup Script

set -e

echo "🚀 Starting Secure Messaging App Development Environment"
echo "=========================================================="

# Check if Rust is installed
if ! command -v rustc &> /dev/null; then
    echo "❌ Rust is not installed. Please install Rust first:"
    echo "   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    exit 1
fi

# Check if Flutter is installed
if ! command -v flutter &> /dev/null; then
    echo "❌ Flutter is not installed. Please install Flutter first:"
    echo "   https://flutter.dev/docs/get-started/install"
    exit 1
fi

# Start backend
echo "📡 Starting backend service..."
cd backend
cargo build --release
cargo run &
BACKEND_PID=$!
cd ..

# Wait for backend to start
echo "⏳ Waiting for backend to start..."
sleep 10

# Check if backend is running
if ! curl -f http://localhost:8080/api/health &> /dev/null; then
    echo "❌ Backend failed to start"
    kill $BACKEND_PID 2>/dev/null || true
    exit 1
fi

echo "✅ Backend started successfully on http://localhost:8080"

# Start Flutter app
echo "📱 Starting Flutter app..."
cd frontend/secure_messaging_app

# Check if Flutter app dependencies are installed
if [ ! -f "pubspec.lock" ] || ! flutter pub get &> /dev/null; then
    echo "📦 Installing Flutter dependencies..."
    flutter pub get
fi

# Start Flutter app (this will run indefinitely)
echo "🎯 Launching Flutter development server..."
flutter run

# Cleanup function
cleanup() {
    echo "🛑 Shutting down services..."
    kill $BACKEND_PID 2>/dev/null || true
    echo "✅ All services stopped"
    exit 0
}

# Trap SIGINT and SIGTERM
trap cleanup SIGINT SIGTERM

# Keep script running
wait