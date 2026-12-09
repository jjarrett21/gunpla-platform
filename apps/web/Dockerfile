# Build context: repo root (npm workspaces)
FROM node:22-alpine AS builder
WORKDIR /app
COPY . .
ARG API_URL
ARG NEXT_PUBLIC_API_URL
ENV API_URL=$API_URL NEXT_PUBLIC_API_URL=$NEXT_PUBLIC_API_URL NEXT_TELEMETRY_DISABLED=1
RUN npm ci && npm run build --workspace=gunpla-web

FROM node:22-alpine
WORKDIR /app
ARG API_URL
ENV API_URL=$API_URL NODE_ENV=production NEXT_TELEMETRY_DISABLED=1 HOSTNAME=0.0.0.0
COPY --from=builder /app/apps/web/.next/standalone ./
COPY --from=builder /app/apps/web/.next/static ./apps/web/.next/static
COPY --from=builder /app/apps/web/public ./apps/web/public
USER node
CMD ["node", "apps/web/server.js"]
