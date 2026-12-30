# Built from this folder, where the lockfile is: docker build apps/site
FROM node:24-alpine AS docs
WORKDIR /site
RUN corepack enable
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY . .
RUN pnpm build && pnpm check

FROM caddy:2-alpine
COPY Caddyfile /etc/caddy/Caddyfile
COPY public /srv
COPY --from=docs /site/docs/.vitepress/dist /srv/docs
