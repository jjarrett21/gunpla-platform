# 🚀 Gunpla Platform Deployment Guide

This guide covers various deployment options for the Gunpla Platform, from local Docker setups to cloud deployments.

## 📋 Prerequisites

- Docker & Docker Compose
- Node.js 18+ (for local builds)
- Rust 1.70+ (for local builds)

## 🐳 Docker Deployment (Recommended)

### Quick Start

1. **Clone and prepare the repository:**
```bash
git clone <your-repo>
cd gunpla-platform
cp env.example .env  # Edit as needed
```

2. **Build and run with Docker Compose:**
```bash
# Development
npm run docker:up

# Production with Nginx
npm run docker:prod
```

3. **Access the application:**
- Web Interface: http://localhost:3000
- API: http://localhost:8080
- With Nginx: http://localhost

### Environment Configuration

Edit `.env` file or set environment variables:

```bash
# Development
NODE_ENV=development
API_URL=http://localhost:8080
NEXT_PUBLIC_API_URL=http://localhost:8080

# Production
NODE_ENV=production
API_URL=https://api.yourdomain.com
NEXT_PUBLIC_API_URL=https://api.yourdomain.com
FRONTEND_URL=https://yourdomain.com
```

### Docker Commands

```bash
# Build containers
npm run docker:build

# Start services
npm run docker:up

# View logs
npm run docker:logs

# Stop services
npm run docker:down

# Production deployment
npm run deploy:production

# Health check
npm run health:check
```

## ☁️ Cloud Deployment Options

### 1. DigitalOcean App Platform

1. **Create a new App on DigitalOcean**
2. **Connect your GitHub repository**
3. **Configure services:**

**Web Service (Frontend):**
```yaml
name: gunpla-web
source_dir: /apps/web
github:
  repo: your-username/gunpla-platform
  branch: main
run_command: npm start
build_command: npm run build
environment_slug: node-js
instance_count: 1
instance_size_slug: basic-xxs
```

**API Service (Backend):**
```yaml
name: gunpla-api
source_dir: /apps/api
dockerfile_path: apps/api/Dockerfile
github:
  repo: your-username/gunpla-platform
  branch: main
http_port: 8080
instance_count: 1
instance_size_slug: basic-xxs
```

4. **Set environment variables:**
```
NODE_ENV=production
FRONTEND_URL=https://your-app.ondigitalocean.app
```

### 2. Railway

1. **Install Railway CLI:**
```bash
npm install -g @railway/cli
railway login
```

2. **Deploy API:**
```bash
cd apps/api
railway login
railway deploy
```

3. **Deploy Web:**
```bash
cd apps/web
railway deploy
```

### 3. AWS ECS/Fargate

1. **Build and push images:**
```bash
# Build images
docker build -t gunpla-api ./apps/api
docker build -t gunpla-web ./apps/web

# Tag for ECR
docker tag gunpla-api:latest 123456789.dkr.ecr.region.amazonaws.com/gunpla-api:latest
docker tag gunpla-web:latest 123456789.dkr.region.amazonaws.com/gunpla-web:latest

# Push to ECR
docker push 123456789.dkr.ecr.region.amazonaws.com/gunpla-api:latest
docker push 123456789.dkr.ecr.region.amazonaws.com/gunpla-web:latest
```

2. **Create ECS task definition and service**
3. **Configure ALB for load balancing**

### 4. Google Cloud Run

```bash
# Build and deploy API
gcloud builds submit --tag gcr.io/PROJECT-ID/gunpla-api ./apps/api
gcloud run deploy --image gcr.io/PROJECT-ID/gunpla-api --platform managed

# Build and deploy Web
gcloud builds submit --tag gcr.io/PROJECT-ID/gunpla-web ./apps/web
gcloud run deploy --image gcr.io/PROJECT-ID/gunpla-web --platform managed
```

## 🖥️ VPS/Server Deployment

### 1. Manual Setup

**Prerequisites:**
```bash
# Install Docker
curl -fsSL https://get.docker.com -o get-docker.sh
sh get-docker.sh

# Install Docker Compose
sudo curl -L "https://github.com/docker/compose/releases/download/v2.20.0/docker-compose-$(uname -s)-$(uname -m)" -o /usr/local/bin/docker-compose
sudo chmod +x /usr/local/bin/docker-compose
```

**Deployment:**
```bash
# Clone repository
git clone <your-repo>
cd gunpla-platform

# Setup environment
cp env.example .env
nano .env  # Edit configuration

# Deploy
npm run deploy:production

# Setup reverse proxy (optional)
# Configure your domain to point to the server
# SSL with Let's Encrypt (recommended)
```

### 2. Using Docker Swarm

```bash
# Initialize swarm
docker swarm init

# Deploy stack
docker stack deploy -c docker-compose.yml -c docker-compose.prod.yml gunpla

# Scale services
docker service scale gunpla_gunpla-web=3
docker service scale gunpla_gunpla-api=2
```

## 🔒 Production Security Checklist

- [ ] Use HTTPS (SSL/TLS certificates)
- [ ] Set proper CORS origins
- [ ] Configure rate limiting
- [ ] Use environment variables for secrets
- [ ] Set up monitoring and logging
- [ ] Configure backup strategies
- [ ] Use non-root users in containers
- [ ] Keep dependencies updated
- [ ] Set up health checks
- [ ] Configure firewall rules

## 📊 Monitoring & Logging

### Health Checks

```bash
# Check application health
curl https://yourdomain.com/api/health
curl https://api.yourdomain.com/health

# Docker health status
docker ps --format "table {{.Names}}\t{{.Status}}"
```

### Monitoring Tools

- **Uptime monitoring**: Uptime Robot, Pingdom
- **Application monitoring**: New Relic, Datadog
- **Log aggregation**: ELK Stack, Fluentd
- **Metrics**: Prometheus + Grafana

## 🚨 Troubleshooting

### Common Issues

1. **CORS errors:**
   - Check FRONTEND_URL environment variable
   - Verify API_URL in frontend

2. **Container startup failures:**
   - Check Docker logs: `docker-compose logs`
   - Verify environment variables
   - Check port conflicts

3. **Build failures:**
   - Ensure Docker has enough memory
   - Check Dockerfile syntax
   - Verify file paths and permissions

### Debug Commands

```bash
# Check container logs
docker-compose logs -f gunpla-api
docker-compose logs -f gunpla-web

# Enter container for debugging
docker-compose exec gunpla-api sh
docker-compose exec gunpla-web sh

# Check container resources
docker stats

# Validate Docker Compose
docker-compose config
```

## 🔄 CI/CD Pipeline

### GitHub Actions Example

Create `.github/workflows/deploy.yml`:

```yaml
name: Deploy to Production

on:
  push:
    branches: [main]

jobs:
  deploy:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v3
      
      - name: Deploy to server
        uses: appleboy/ssh-action@v0.1.5
        with:
          host: ${{ secrets.HOST }}
          username: ${{ secrets.USERNAME }}
          key: ${{ secrets.KEY }}
          script: |
            cd /path/to/gunpla-platform
            git pull origin main
            npm run deploy:production
```

## 📞 Support

If you encounter issues during deployment:

1. Check the [Troubleshooting](#-troubleshooting) section
2. Review Docker and application logs
3. Verify environment configuration
4. Check health endpoints
5. Open an issue on GitHub

---

**Happy Deploying!** 🚀🤖 