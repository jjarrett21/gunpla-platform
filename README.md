update# 🤖 Gunpla Platform

A comprehensive platform for discovering Gundam model kits (Gunpla) and accessing their build instructions. Users can search for specific kits by name and view PDF manuals with step-by-step build instructions.

## ✨ Features

- **🔍 Smart Search**: Search for Gundam kits by name, series, or model number
- **📄 PDF Manuals**: View build instructions directly in the browser
- **📊 Model Database**: Browse a comprehensive collection of Gunpla models
- **🎯 Multi-Source Scraping**: Aggregates data from multiple Gunpla retailers and databases
- **📱 Responsive UI**: Modern, mobile-friendly interface

## 🏗️ Architecture

This is a monorepo containing:

- **Frontend (`apps/web`)**: Next.js React application
- **API (`apps/api`)**: Rust-based REST API server
- **Scraper (`apps/scraper`)**: Web scraper for gathering Gunpla data and PDFs
- **UI (`packages/ui`)**: Shared React components

## 🚀 Quick Start

### Prerequisites

- Node.js 18+ 
- Rust 1.70+
- npm or yarn

### Installation

1. Clone the repository:
```bash
git clone <your-repo-url>
cd gunpla-platform
```

2. Install dependencies:
```bash
npm install
```

3. Install Rust dependencies:
```bash
cd apps/api && cargo build
cd ../scraper && cargo build
cd ../..
```

### Running the Application

#### Option 1: Run Everything Together
```bash
npm run start:all
```

This will start both the API server (port 8080) and web frontend (port 3000) concurrently.

#### Option 2: Run Components Separately

1. **Start the API server**:
```bash
npm run dev:api
# or directly: cd apps/api && cargo run
```

2. **Start the web frontend**:
```bash
npm run dev:web
# or directly: cd apps/web && npm run dev
```

3. **Run the scraper** (optional):
```bash
npm run run:scraper
# or directly: cd apps/scraper && cargo run
```

### Access the Application

- **Web Interface**: http://localhost:3000
- **API Endpoints**: http://localhost:8080
  - `GET /api/v1/gunpla` - List all models
  - `GET /api/v1/gunpla/search?q=<query>` - Search models

## 🎯 How to Use

### Searching for Gundam Kits

1. **Open the web interface** at http://localhost:3000
2. **Use the search bar** at the top to enter a Gundam kit name:
   - Try "Barbatos" for Iron-Blooded Orphans kits
   - Try "RX-78" for the original Gundam
   - Try "Strike Freedom" for SEED Destiny kits
   - Try "Wing Zero" for Gundam Wing kits
3. **Click on search results** to view details
4. **Click "📄 Manual"** to view PDF build instructions

### Viewing Build Instructions

When you find a kit with an available manual:
1. Click the "📄 Manual" button on the model card
2. The PDF will open in a modal window
3. Use browser controls to zoom, navigate pages
4. Click "✕ Close" to return to the main interface

## 🛠️ Development

### Project Structure

```
gunpla-platform/
├── apps/
│   ├── web/          # Next.js frontend
│   ├── api/          # Rust API server  
│   ├── scraper/      # Data scraper
│   └── docs/         # Documentation
├── packages/
│   ├── ui/           # Shared React components
│   ├── eslint-config/
│   └── typescript-config/
└── package.json      # Root package.json
```

### Available Scripts

- `npm run dev` - Start all development servers
- `npm run dev:web` - Start only the web frontend
- `npm run dev:api` - Start only the API server
- `npm run run:scraper` - Run the scraper once
- `npm run build` - Build all applications
- `npm run lint` - Lint all code

### API Endpoints

The Rust API provides the following endpoints:

#### `GET /api/v1/gunpla`
Returns all available Gunpla models.

**Response:**
```json
[
  {
    "id": "uuid",
    "name": "RX-78-2 Gundam (Real Grade)",
    "series": "Mobile Suit Gundam",
    "scale": "1/144",
    "price": 2200,
    "images": ["https://..."],
    "source_url": "https://...",
    "scraped_at": "2024-01-01T00:00:00Z",
    "description": "The original Gundam...",
    "manual_url": "https://...pdf"
  }
]
```

#### `GET /api/v1/gunpla/search?q={query}`
Search for Gunpla models by name, series, or scale.

**Parameters:**
- `q` (required): Search query string

**Response:** Same format as `/api/v1/gunpla` but filtered results.

### Scraper Functionality

The scraper searches multiple sources for Gunpla data:

- **HobbyLink Japan**: Product information and images
- **Dalong.net**: Comprehensive reviews and manual scans
- **1999.co.jp**: Japanese retailer data

The scraper can find and associate PDF manuals with model kits automatically.

## 📝 Example Searches

Try these searches to see the system in action:

- **"Barbatos"** - Find Iron-Blooded Orphans kits
- **"RX-78-2"** or **"Granddaddy"** - Original Gundam
- **"Strike Freedom"** - SEED Destiny ultimate machine
- **"Wing Zero"** - Gundam Wing's iconic suit
- **"Nu Gundam"** - Char's Counterattack finale

## 🤝 Contributing

1. Fork the repository
2. Create a feature branch: `git checkout -b feature/amazing-feature`
3. Commit your changes: `git commit -m 'Add amazing feature'`
4. Push to the branch: `git push origin feature/amazing-feature`
5. Open a Pull Request

## 📄 License

This project is licensed under the MIT License - see the LICENSE file for details.

## 🙏 Acknowledgments

- **Dalong.net** - Comprehensive Gunpla reviews and manual archives
- **HobbyLink Japan** - Gunpla product database
- **Bandai Hobby** - Official Gunpla manufacturer
- **Gunpla community** - For inspiration and feedback

---

**Happy Building!** 🛠️🤖
