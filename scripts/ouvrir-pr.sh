#!/usr/bin/env bash
# Ouvre une pull request pour le travail de la branche courante, au nom du
# compte GitHub connecté sur ce poste (gh auth login).
#
# À lancer à la fin d'une session de travail, depuis sa branche de ticket :
#   scripts/ouvrir-pr.sh             # pousse la branche et ouvre la PR
#   scripts/ouvrir-pr.sh --dry-run   # affiche seulement l'aperçu
#
# Prérequis : git, GitHub CLI (https://cli.github.com) et `gh auth login`.
# Sous Windows : lancer depuis Git Bash.

set -euo pipefail

BASE=main
DRY_RUN=false
if [[ "${1:-}" == "--dry-run" ]]; then
  DRY_RUN=true
fi

die() {
  echo "Erreur : $*" >&2
  exit 1
}

ask_yes() {
  local answer
  read -r -p "$1 [o/N] " answer
  [[ "$answer" =~ ^[oO]$ ]]
}

command -v git >/dev/null || die "git n'est pas installé."
command -v gh >/dev/null || die "GitHub CLI (gh) n'est pas installé : https://cli.github.com"
git rev-parse --is-inside-work-tree >/dev/null 2>&1 || die "lance ce script depuis le dépôt GreenScore."
cd "$(git rev-parse --show-toplevel)"

# 1. Qui ouvre la PR : le compte GitHub connecté sur ce poste.
LOGIN=$(gh api user --jq .login 2>/dev/null) || die "connecte-toi d'abord avec : gh auth login"
MY_EMAIL=$(git config user.email || true)
[[ -n "$MY_EMAIL" ]] || die "configure ton identité : git config user.email \"ton@email\""

# 2. Branche de travail propre.
BRANCH=$(git branch --show-current)
[[ -n "$BRANCH" ]] || die "aucune branche active."
[[ "$BRANCH" != "$BASE" ]] || die "tu es sur $BASE. Crée une branche de ticket : git switch -c <ticket>-<sujet>"
[[ -z "$(git status --porcelain)" ]] || die "il reste des modifications non commitées (voir git status)."

git fetch -q origin "$BASE"
COMMITS=$(git log --reverse --format='%h|%an|%ae|%s' "origin/$BASE..HEAD")
[[ -n "$COMMITS" ]] || die "aucun nouveau commit sur $BRANCH par rapport à $BASE."

# 3. Les commits : une PR présente le travail de la personne qui l'ouvre.
echo "Compte GitHub : $LOGIN"
echo "Branche       : $BRANCH -> $BASE"
echo "Commits :"
OTHERS=0
while IFS='|' read -r hash author email subject; do
  if [[ "$email" == "$MY_EMAIL" ]]; then
    echo "  $hash $subject"
  else
    echo "  $hash $subject   <- pas à ton nom ($author)"
    OTHERS=$((OTHERS + 1))
  fi
done <<< "$COMMITS"

if (( OTHERS > 0 )); then
  echo
  echo "Attention : $OTHERS commit(s) de cette branche ne sont pas à ton nom."
  echo "Une PR présente ton travail : n'y mets que tes commits, ou cite clairement leur auteur dans la description."
  ask_yes "Continuer quand même ?" || exit 1
fi

# 4. Description de la PR.
echo
read -r -p "Numéro du ticket Plane (ex. 34) : " TICKET
[[ "$TICKET" =~ ^[0-9]+$ ]] || die "numéro de ticket invalide : $TICKET"

DEFAULT_TITLE=$(git log -1 --format=%s "$(git rev-list --reverse "origin/$BASE..HEAD" | head -1)")
read -r -p "Titre de la PR [$DEFAULT_TITLE] : " TITLE
TITLE=${TITLE:-$DEFAULT_TITLE}
read -r -p "Comment tester (une ligne) : " HOW_TO_TEST
read -r -p "Ce qui n'est pas fait (vide si rien) : " NOT_DONE
echo "Si ce travail a été fait plus tôt sur ton poste sans être commité, indique la vraie période."
read -r -p "Période réelle du travail (ex. du 12/11 au 27/11 ; vide si c'est aujourd'hui) : " WORK_PERIOD
read -r -p "Assistant d'IA utilisé ? (vide si aucun, sinon lequel et pour quoi) : " AI_USE

BODY_FILE=$(mktemp)
trap 'rm -f "$BODY_FILE"' EXIT
{
  echo "## Description"
  echo
  while IFS='|' read -r hash _author _email subject; do
    echo "- $subject ($hash)"
  done <<< "$COMMITS"
  if [[ -n "$WORK_PERIOD" ]]; then
    echo
    echo "Travail réalisé sur mon poste $WORK_PERIOD, versionné et déposé le $(date +%d/%m/%Y)."
  fi
  echo
  echo "## Ticket Plane"
  echo
  echo "PROJETGREE-$TICKET"
  echo
  echo "## Comment tester"
  echo
  echo "${HOW_TO_TEST:-À compléter.}"
  echo
  echo "## Ce qui n'est pas fait"
  echo
  echo "${NOT_DONE:-Rien.}"
  echo
  echo "## Usage de l'IA"
  echo
  echo "${AI_USE:-Aucun.}"
} > "$BODY_FILE"

echo
echo "----- Aperçu -----"
echo "Titre : $TITLE"
echo
cat "$BODY_FILE"
echo "------------------"

if $DRY_RUN; then
  echo "Mode --dry-run : rien n'a été envoyé."
  exit 0
fi

# 5. Envoi.
ask_yes "Pousser $BRANCH et ouvrir la PR en tant que $LOGIN ?" || exit 1
git push -u origin "$BRANCH"
gh pr create --base "$BASE" --head "$BRANCH" --title "$TITLE" --body-file "$BODY_FILE"
