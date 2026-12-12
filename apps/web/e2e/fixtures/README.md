# E2E fixtures

## Published build (local catalog only)

1. Copy step images into the API filesystem store (from `apps/web/public/e2e/step.webp`):

   ```bash
   mkdir -p ../../data/objects/kits/642/steps
   for i in 0 1 2 3 4; do
     cp ../../public/e2e/step.webp "../../data/objects/kits/642/steps/${i}-e2e0000${i}.webp"
   done
   ```

2. Seed the database (refuses any database other than `gunpla_catalog`, and any TCP connection — local Unix socket only):

   ```bash
   env -u PGHOST -u PGHOSTADDR -u PGPORT -u PGSERVICE psql -X -v ON_ERROR_STOP=1 "postgres:///gunpla_catalog" -f seed-published-build.sql
   ```

Or from `apps/web`: `npm run e2e:seed-local`
