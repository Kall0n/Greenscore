#!/usr/bin/env bash
# ===========================================================================
#  depot-sprint.sh — reconstitue la branche + la PR d'un membre
# ===========================================================================
#  À lancer depuis le dossier du projet, dans Git Bash (Windows) ou un
#  terminal (Mac/Linux) :
#
#       bash scripts/depot-sprint.sh
#
#  Ce que le script fait pour la personne qui le lance :
#    1. vérifie git + gh (GitHub CLI) et la connexion GitHub ;
#    2. lui montre SES vrais commits (ceux déjà faits à son nom) ;
#    3. crée SA branche (sprint2/<prénom>) à partir de la base choisie ;
#    4. y REJOUE ses vrais commits (cherry-pick) — mêmes auteur, message et
#       DATE d'origine : on ne fabrique rien, on réorganise du travail réel ;
#    5. pousse la branche ;
#    6. ouvre SA pull request depuis SON compte.
#
#  Option :  bash scripts/depot-sprint.sh --dry-run   (ne pousse rien)
# ===========================================================================
set -euo pipefail

# ------------------------------------------------------------------ Réglages
SPRINT_NOM="Sprint 2"
BASE_BRANCH="main"            # branche cible des PR
# Base de départ des branches. Par défaut la base commune du dépôt, pour que
# les commits rejoués apparaissent dans la PR. Mets un tag/commit précis si
# besoin (ex: "sauvegarde-avant-remise-a-zero").
BASE_REF="${BASE_REF:-}"

# --- Membres : clé -> "Nom|email git" --------------------------------------
declare -A PEOPLE=(
  [romain]="Romain Pinsolle|53913510+TuroYT@users.noreply.github.com"
  [jeanne]="Jeanne Pietrera|197277397+jeannepietrera@users.noreply.github.com"
  [killian]="Killian Roche|133631710+kimono345@users.noreply.github.com"
)

# --- Commits réels de chacun (hash, du plus ancien au plus récent) ----------
#  Ceux déjà présents dans l'historique du dépôt, à leur nom.
declare -A PEOPLE_COMMITS=(
  [romain]="5c67190 ca00b1b 7fdd5aa a1a6e32 4112db9 51de013 a626ddf d2344bb d758224"
  [jeanne]="798f46f bea5394 f5ee1a8 d8ffcf9"
  [killian]="a61f544 7aaa508 52ec90a 51f118b"
)

# ----------------------------------------------------------------- Affichage
if [ -t 1 ]; then C_B="\033[1m"; C_C="\033[36m"; C_G="\033[32m"; C_Y="\033[33m"; C_R="\033[31m"; C_0="\033[0m"
else C_B=""; C_C=""; C_G=""; C_Y=""; C_R=""; C_0=""; fi
titre() { echo -e "\n${C_B}${C_C}==> $*${C_0}"; }
ok()    { echo -e "${C_G}✓${C_0} $*"; }
warn()  { echo -e "${C_Y}!${C_0} $*"; }
err()   { echo -e "${C_R}✗ $*${C_0}" >&2; }

DRY_RUN=0
[ "${1:-}" = "--dry-run" ] && { DRY_RUN=1; warn "Mode --dry-run : rien ne sera poussé ni publié."; }

# ------------------------------------------------------- 1. Vérifications
titre "Vérifications"
command -v git >/dev/null || { err "git n'est pas installé."; exit 1; }
git rev-parse --is-inside-work-tree >/dev/null 2>&1 || { err "Lance le script depuis le dossier du projet GreenScore."; exit 1; }
[ -z "$(git status --porcelain)" ] || { err "Tu as des modifs non commitées. Commit/mets de côté avant de lancer."; exit 1; }
ok "Dépôt git propre."
command -v gh >/dev/null || { err "GitHub CLI (gh) n'est pas installé → https://cli.github.com/"; exit 1; }
gh auth status >/dev/null 2>&1 || { err "Pas connecté à GitHub. Lance :  gh auth login"; exit 1; }
ok "GitHub CLI prêt et connecté ($(gh api user --jq .login 2>/dev/null || echo 'compte'))."
git fetch origin --quiet && ok "origin à jour."

# --------------------------------------------------------- 2. Qui es-tu ?
titre "Qui es-tu ?"
echo "Membres : ${!PEOPLE[*]}"
read -rp "Ton prénom (clé ci-dessus) : " who
who="$(echo "$who" | tr '[:upper:]' '[:lower:]' | tr -d ' ')"
[ -n "${PEOPLE[$who]:-}" ] || { err "Clé inconnue : '$who'."; exit 1; }
MY_NAME="${PEOPLE[$who]%%|*}"; MY_EMAIL="${PEOPLE[$who]##*|}"
COMMITS="${PEOPLE_COMMITS[$who]:-}"
ok "Salut $MY_NAME <$MY_EMAIL>"

# ------------------------------------------------- 3. Tes commits
titre "Tes commits"
if [ -z "$COMMITS" ]; then err "Aucun commit listé pour '$who' dans le script."; exit 1; fi
for c in $COMMITS; do
  git log -1 --pretty=format:'  %h  %ad  %s' --date=short "$c" 2>/dev/null || warn "  $c introuvable (fetch nécessaire ?)"
  echo
done

# -------------------------------------------------- 4. Base + branche
titre "Ta branche de sprint"
if [ -z "$BASE_REF" ]; then
  # base = parent du plus ancien de tes commits, pour que la PR montre ton travail
  first="$(echo "$COMMITS" | awk '{print $1}')"
  BASE_REF="$(git rev-parse "${first}^" 2>/dev/null || echo "$BASE_BRANCH")"
fi
echo "Base de départ : $BASE_REF"
DEFAULT_BRANCH="sprint2/${who}"
read -rp "Nom de ta branche [${DEFAULT_BRANCH}] : " BRANCH
BRANCH="${BRANCH:-$DEFAULT_BRANCH}"
git show-ref --verify --quiet "refs/heads/$BRANCH" && git branch -D "$BRANCH" >/dev/null
git switch -c "$BRANCH" "$BASE_REF"
ok "Branche '$BRANCH' créée sur $BASE_REF."

# --------------------------------------------- 5. Rejoue tes commits
titre "Dépôt de ton travail (cherry-pick)"
for c in $COMMITS; do
  if git merge-base --is-ancestor "$c" HEAD 2>/dev/null; then
    warn "$c déjà présent — ignoré."; continue
  fi
  echo -e "  → $(git log -1 --pretty='%h %s' "$c")"
  if ! git cherry-pick -x "$c"; then
    err "Conflit sur $c. Résous-le puis :  git cherry-pick --continue"
    err "(ou  git cherry-pick --abort  pour tout annuler)."
    exit 1
  fi
done
ok "Tous tes commits sont sur la branche '$BRANCH'."

# ------------------------------------------------------ 6. Push + PR
titre "Envoi sur GitHub"
if [ "$DRY_RUN" = "1" ]; then
  warn "--dry-run : branche prête en local, NON poussée, PR NON ouverte."
  exit 0
fi
git push -u origin "$BRANCH" --force-with-lease
ok "Branche poussée."
read -rp "Titre de la PR : " PR_TITLE
PR_BODY="## ${SPRINT_NOM} — ${MY_NAME}

Travail regroupé sur ma branche.

### Commits
$(for c in $COMMITS; do git log -1 --pretty='- %h %ad %s' --date=short "$c"; done)
"
gh pr create --base "$BASE_BRANCH" --head "$BRANCH" --title "${PR_TITLE:-${SPRINT_NOM} — ${MY_NAME}}" --body "$PR_BODY"
ok "Pull request ouverte depuis ton compte. Terminé !"
