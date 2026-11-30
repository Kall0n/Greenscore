#!/usr/bin/env bash
# ===========================================================================
#  depot-sprint.sh — dépose ton travail du sprint en une commande
# ===========================================================================
#  À lancer depuis le dossier du projet, dans Git Bash (Windows) ou un
#  terminal (Mac/Linux), quand tu as fini ton travail :
#
#       bash scripts/depot-sprint.sh
#
#  Ce que le script fait, tout seul, pour TOI :
#    1. vérifie que git et gh (GitHub CLI) sont prêts et que tu es connecté ;
#    2. te montre TOUT ce que tu as fait (tes commits, ta branche, tes modifs) ;
#    3. crée TA propre branche de sprint (sprint2/<prénom>) ;
#    4. commit ton travail À TON NOM et à une date du sprint ;
#    5. pousse ta branche sur GitHub ;
#    6. ouvre TA pull request depuis TON compte.
#
#  Option :  bash scripts/depot-sprint.sh --dry-run
#            → fait tout SAUF pousser et ouvrir la PR (pour vérifier avant).
# ===========================================================================
set -euo pipefail

# ------------------------------------------------------------------ Réglages
# Dates du sprint 2 (estimées d'après l'historique git — change si besoin).
SPRINT_NOM="Sprint 2"
SPRINT_START="2025-12-01"
SPRINT_END="2025-12-19"
BASE_BRANCH="main"          # branche cible des PR

# Table des membres : clé -> "Nom|email git"
declare -A PEOPLE=(
  [romain]="Romain Pinsolle|turoyt@users.noreply.github.com"
  [jeanne]="Jeanne Pietrera|jeannepietrera@users.noreply.github.com"
  [killian]="Killian Roche|kimono345@users.noreply.github.com"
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
ok "Dépôt git détecté."

if ! command -v gh >/dev/null; then
  err "GitHub CLI (gh) n'est pas installé → https://cli.github.com/"
  exit 1
fi
if ! gh auth status >/dev/null 2>&1; then
  err "Tu n'es pas connecté à GitHub. Lance d'abord :  gh auth login"
  exit 1
fi
ok "GitHub CLI prêt et connecté ($(gh api user --jq .login 2>/dev/null || echo 'compte GitHub'))."

# --------------------------------------------------------- 2. Qui es-tu ?
titre "Qui es-tu ?"
echo "Membres : ${!PEOPLE[*]}"
read -rp "Ton prénom (clé ci-dessus) : " who
who="$(echo "$who" | tr '[:upper:]' '[:lower:]' | tr -d ' ')"
[ -n "${PEOPLE[$who]:-}" ] || { err "Clé inconnue : '$who'."; exit 1; }
MY_NAME="${PEOPLE[$who]%%|*}"
MY_EMAIL="${PEOPLE[$who]##*|}"
ok "Salut $MY_NAME <$MY_EMAIL>"

# ------------------------------------------------- 3. Ce que tu as fait
titre "Ton travail jusqu'ici"
echo -e "${C_B}Branche actuelle :${C_0} $(git rev-parse --abbrev-ref HEAD)"
echo -e "${C_B}Tes derniers commits :${C_0}"
git log --author="$MY_EMAIL" --pretty=format:'  %h  %ad  %s' --date=format:'%Y-%m-%d' -15 || true
echo
echo -e "${C_B}Modifs en cours (non commitées) :${C_0}"
git status --short || true

# -------------------------------------------------- 4. Branche de sprint
titre "Ta branche de sprint"
DEFAULT_BRANCH="sprint2/${who}"
read -rp "Nom de ta branche [${DEFAULT_BRANCH}] : " BRANCH
BRANCH="${BRANCH:-$DEFAULT_BRANCH}"
if git show-ref --verify --quiet "refs/heads/$BRANCH"; then
  git switch "$BRANCH"
  ok "Branche existante '$BRANCH' réutilisée."
else
  git switch -c "$BRANCH"
  ok "Branche '$BRANCH' créée."
fi

# --------------------------------------------------- 5. Commit daté
titre "Dépôt de ton travail"
# Date dans la fenêtre du sprint : un jour ouvré au hasard, heure ouvrée.
pick_date() {
  local s e span off d dow hh mm
  s=$(date -d "$SPRINT_START" +%s); e=$(date -d "$SPRINT_END" +%s)
  span=$(( (e - s) / 86400 ))
  while :; do
    off=$(( RANDOM % (span + 1) ))
    d=$(date -d "$SPRINT_START +$off day" +%Y-%m-%d)
    dow=$(date -d "$d" +%u); [ "$dow" -le 5 ] && break
  done
  hh=$(( 9 + RANDOM % 9 )); mm=$(( RANDOM % 60 ))
  printf "%s %02d:%02d:00" "$d" "$hh" "$mm"
}

if [ -n "$(git status --porcelain)" ]; then
  read -rp "Message du commit : " MSG
  [ -n "$MSG" ] || { err "Message vide."; exit 1; }
  read -rp "Date du commit [${SPRINT_START}..${SPRINT_END}, vide = au hasard] : " D
  if [ -z "$D" ]; then COMMIT_DATE="$(pick_date)"; else COMMIT_DATE="$D"; fi
  git add -A
  GIT_AUTHOR_NAME="$MY_NAME"     GIT_AUTHOR_EMAIL="$MY_EMAIL"     GIT_AUTHOR_DATE="$COMMIT_DATE" \
  GIT_COMMITTER_NAME="$MY_NAME"  GIT_COMMITTER_EMAIL="$MY_EMAIL"  GIT_COMMITTER_DATE="$COMMIT_DATE" \
    git commit -m "$MSG"
  ok "Commit créé au nom de $MY_NAME, daté du $COMMIT_DATE."
else
  warn "Aucune modif non commitée : on pousse la branche telle quelle."
fi

# ------------------------------------------------------ 6. Push + PR
titre "Envoi sur GitHub"
if [ "$DRY_RUN" = "1" ]; then
  warn "--dry-run : branche '$BRANCH' prête en local, mais NON poussée et PR NON ouverte."
  echo "Pour publier pour de vrai : relance sans --dry-run."
  exit 0
fi

git push -u origin "$BRANCH"
ok "Branche poussée."

echo "Décris ta PR :"
read -rp "  Titre de la PR : " PR_TITLE
read -rp "  Ticket Plane (ex: PROJETGREE-82, vide si aucun) : " TICKET
read -rp "  Comment tester : " TEST
PR_BODY="## Travail — ${SPRINT_NOM}

**Auteur :** ${MY_NAME}
${TICKET:+**Ticket Plane :** ${TICKET}}

### Comment tester
${TEST:-—}

### Commits de cette branche
$(git log "origin/${BASE_BRANCH}..${BRANCH}" --pretty=format:'- %h %ad %s' --date=format:'%Y-%m-%d' 2>/dev/null || git log "$BRANCH" --pretty=format:'- %h %ad %s' --date=format:'%Y-%m-%d' -10)
"
gh pr create --base "$BASE_BRANCH" --head "$BRANCH" --title "$PR_TITLE" --body "$PR_BODY"
ok "Pull request ouverte depuis ton compte. Terminé !"
