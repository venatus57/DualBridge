<p align="center">
  <img src="docs/images/banner.fr.webp" width="100%" alt="DualBridge : les manettes PS4, PS5 et Switch Pro dans tous les jeux PC">
</p>

<p align="center">
  <a href="https://github.com/venatus57/DualBridge/releases/latest"><img alt="Télécharger la dernière version" src="https://img.shields.io/github/v/release/venatus57/DualBridge?style=for-the-badge&label=t%C3%A9l%C3%A9charger&color=d9ff3d&labelColor=16161b"></a>
  <img alt="Windows et macOS" src="https://img.shields.io/badge/Windows%20%C2%B7%20macOS-2c2c35?style=for-the-badge">
  <img alt="Manettes PS4, PS5 et Switch Pro" src="https://img.shields.io/badge/PS4%20%C2%B7%20PS5%20%C2%B7%20Switch%20Pro-2c2c35?style=for-the-badge">
  <a href="LICENSE"><img alt="Licence GPL-3.0" src="https://img.shields.io/badge/licence-GPL--3.0-f2efe6?style=for-the-badge&labelColor=16161b"></a>
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Français</b>
</p>

<p align="center">
  <b>Vos manettes PlayStation et Switch Pro, dans tous les jeux PC.</b><br>
  DualBridge gère jusqu'à 8 manettes à la fois et donne à chacune sa couleur, son profil et ses vibrations.<br>
  Gratuit et open source.
</p>

<p align="center">
  <a href="#télécharger">Télécharger</a> ·
  <a href="#fonctionnalités">Fonctionnalités</a> ·
  <a href="#questions">Questions</a> ·
  <a href="#pour-les-développeurs">Pour les développeurs</a>
</p>

<p align="center">
  <img src="docs/images/controllers.fr.webp" width="100%" alt="La page Manettes : une DualSense, une DualShock 4 et une manette Pro, chacune avec son numéro de joueur, sa couleur, sa batterie et ses boutons en direct">
</p>

## Télécharger

1. Ouvrez la **[dernière version](https://github.com/venatus57/DualBridge/releases/latest)** et téléchargez l'installateur :
   - **Windows :** `DualBridge_x.y.z_x64-setup.exe`
   - **macOS :** `DualBridge_x.y.z_universal.dmg`
2. Installez-le. Sur Windows, l'installateur propose les deux pilotes dont DualBridge a besoin : **ViGEmBus** (manette Xbox virtuelle) et **HidHide** (évite que les jeux voient chaque manette en double).
3. Branchez une manette en USB, ou appairez-la en Bluetooth. Un petit assistant règle le reste en moins d'une minute.

> [!NOTE]
> L'application n'est pas encore signée. Sur Windows, cliquez sur **Informations complémentaires** puis **Exécuter quand même**. Sur macOS, autorisez l'app dans **Réglages Système > Confidentialité et sécurité**.

Une fois installé, DualBridge vous prévient quand une nouvelle version sort et l'installe en un clic.

## Fonctionnalités

### Marche dans tous les jeux

- **Manettes PS4 (DualShock 4), PS5 (DualSense, DualSense Edge) et Switch Pro**, en USB ou en Bluetooth.
- **Chaque manette apparaît comme une manette Xbox** sur Windows, et la vraie est cachée : les jeux ne la voient jamais en double.
- **Jusqu'à 8 manettes à la fois**, de modèles différents. Chacune a son numéro de joueur (P1 à P8), sa couleur et son profil.
- **Faible latence** : chaque manette est lue en priorité, sur son propre fil d'exécution, et sa carte affiche en direct le délai ajouté par DualBridge.

### Une couleur par joueur

Chaque joueur a sa propre couleur de barre lumineuse, ou choisissez un effet : fixe, respiration, arc-en-ciel, votre propre cycle de couleurs, stroboscope ou niveau de batterie. Les changements s'affichent tout de suite sur la manette. Vous pouvez aussi régler la luminosité, l'alerte de batterie faible et les voyants joueur de la DualSense.

<p align="center">
  <img src="docs/images/lighting.fr.webp" width="100%" alt="La page Lumière : les effets lumineux et un aperçu en direct de la barre lumineuse de la DualSense">
</p>

### Mode soirée

Répartissez les joueurs en 2 à 4 équipes, ou tirez-les au sort. Chaque manette s'allume à la couleur de son équipe, le tableau des scores suit la soirée, et les manettes des gagnants font la fête.

<p align="center">
  <img src="docs/images/party.fr.webp" width="100%" alt="La page Soirée : les Rouges mènent face aux Bleus, une victoire à zéro">
</p>

### Des téléphones en renfort

Pas assez de manettes ? Jusqu'à 4 téléphones sur le même Wi-Fi scannent un QR code et deviennent des manettes Xbox (Windows), à la couleur de leur équipe, avec vibrations sur Android. Rien à installer, et le stick et les boutons tombent juste sous les pouces.

<p align="center">
  <img src="docs/images/phones.fr.webp" width="100%" alt="La carte des téléphones : un QR code à scanner, trois étapes, et un téléphone qui a rejoint la partie">
</p>

<p align="center">
  <img src="docs/images/phone.fr.webp" width="82%" alt="Un téléphone tenu à l'horizontale devenu manette : un stick à gauche, A, B, X et Y à droite, gâchettes et boutons de tranche en haut">
</p>

### Des vibrations qui apprennent chaque jeu

En plus des vibrations du jeu, la manette répond à vos propres gestes : un petit coup quand vous sautez, un choc quand vous frappez, un grondement pendant que vous chargez une attaque. En mode **Automatique**, DualBridge reconnaît le jeu que vous lancez (par son programme, ses tags Steam ou son nom), choisit des effets adaptés à son genre et apprend votre façon d'y jouer : une touche martelée frappe comme un combo, une touche maintenue se charge.

<p align="center">
  <img src="docs/images/vibration.fr.webp" width="100%" alt="Les réglages de vibration : le mode Automatique a reconnu Brawlhalla comme un jeu de combat et apprend la façon d'y jouer">
</p>

### Pensé pour les jeux de combat et de plateforme

- **Directions nettes avec déclenchement rapide** : le stick fonctionne comme les flèches d'un clavier, et une direction s'active dès que vous poussez un peu et se relâche dès que vous relâchez un peu. Dashs et demi-tours plus rapides.
- **Historique des touches**, comme dans les jeux de combat : chaque entrée avec sa durée en frames, pour travailler les timings et les combos.
- **Compteur d'appuis** : choisissez un bouton et voyez combien de fois, et à quelle vitesse, vous appuyez dessus.

<table>
  <tr>
    <td width="50%"><img src="docs/images/sticks.fr.webp" alt="Les réglages du stick : directions nettes et déclenchement rapide"></td>
    <td width="50%"><img src="docs/images/history.fr.webp" alt="L'historique des touches avec la durée en frames sur une manette, le compteur d'appuis sur une autre"></td>
  </tr>
</table>

### Prêt en une minute

Un petit assistant vérifie les pilotes, trouve votre manette et choisit sa couleur. Ensuite, DualBridge démarre avec l'ordinateur, attend dans la zone de notification et change de profil tout seul pour les jeux associés.

<table>
  <tr>
    <td width="50%"><img src="docs/images/welcome.fr.webp" alt="L'assistant de bienvenue, étape 1 sur 5"></td>
    <td width="50%"><img src="docs/images/settings.fr.webp" alt="La page Réglages : options générales, mode souris et pilotes"></td>
  </tr>
</table>

### Et aussi

- **Profils** : réassignation des boutons, zones mortes et courbes des sticks, réglages des gâchettes, gâchettes adaptatives de la DualSense et vibrations, avec changement automatique pour les jeux associés.
- **Appairage Bluetooth depuis l'app** (Windows) : trouvez les manettes en mode appairage, appairez-les, ou oubliez celle qui ne se reconnecte plus.
- **Batterie** : niveau de chaque manette, économiseur de batterie, extinction depuis l'app et extinction automatique en cas d'inactivité.
- **Alertes sur la manette** : elle clignote et vibre à 15 % et à 5 % de batterie, s'allume en vert une fois chargée, et les autres clignotent quand la manette d'un joueur se déconnecte.
- **Mode souris** (Windows) : le pavé tactile devient une souris. Un doigt déplace le pointeur, deux font défiler, et appuyer dessus clique.
- **En français et en anglais**, avec les mises à jour automatiques et une icône dans la zone de notification.

## Questions

<details>
<summary><b>Un jeu voit ma manette en double</b></summary>

Installez **HidHide** (l'installateur Windows le propose, sinon allez dans **Réglages > Pilotes**), puis activez **Empêcher les jeux de voir mes manettes en double**. Fermez DS4Windows ou DSX s'ils sont ouverts : DualBridge vous prévient quand c'est le cas. Dans les jeux Steam, si vous avez encore des entrées en double, désactivez Steam Input pour les manettes PlayStation (**Steam > Paramètres > Manette**), ou pour ce jeu dans ses propriétés.

</details>

<details>
<summary><b>Est-ce que ça marche sur macOS ?</b></summary>

Oui. Sur macOS, la plupart des jeux gèrent directement les manettes PlayStation, et DualBridge ajoute la lumière, la batterie et les profils. La première fois, macOS vous demande d'autoriser la **Surveillance de l'entrée** pour DualBridge (**Réglages Système > Confidentialité et sécurité**). Il n'y a pas de manette Xbox virtuelle sur macOS (il faut l'accord d'Apple) : les téléphones-manettes et le mode souris sont donc réservés à Windows.

</details>

<details>
<summary><b>Quelles manettes sont compatibles ?</b></summary>

La DualShock 4 (PS4), la DualSense et la DualSense Edge (PS5), et la manette Pro de la Nintendo Switch, en USB ou en Bluetooth, jusqu'à 8 à la fois et dans n'importe quel mélange. Certaines fonctions doivent encore être testées sur plus de manettes : vos retours sont les bienvenus (voir la [liste de tests matériels](docs/hardware-testing.md), en anglais).

</details>

<details>
<summary><b>De quoi un téléphone a-t-il besoin pour jouer ?</b></summary>

D'un navigateur et du même Wi-Fi que le PC : rien à installer. Dans la page **Soirée**, cliquez sur **Accepter les téléphones**, scannez le QR code, choisissez un pseudo et tournez le téléphone. Si Windows le demande, autorisez DualBridge sur les réseaux privés. Les vibrations marchent sur Android.

</details>

<details>
<summary><b>Windows affiche « Windows a protégé votre ordinateur »</b></summary>

DualBridge n'est pas encore signé, donc Windows ne le connaît pas. Cliquez sur **Informations complémentaires**, puis **Exécuter quand même**. Les installateurs sont compilés à partir de ce dépôt par GitHub Actions.

</details>

## Pour les développeurs

DualBridge est écrit en **Rust** (protocoles des manettes, moteur de lumière, boucle d'entrée à faible latence), avec une app **[Tauri 2](https://tauri.app)** et une interface **Svelte**. GitHub Actions compile les installateurs Windows et macOS.

Prérequis : [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 22, et sur Linux les
[bibliothèques système de Tauri](https://tauri.app/start/prerequisites/) ainsi que `libudev-dev`.

```sh
cd app
npm install
npm run tauri dev                     # lancer l'app
DUALBRIDGE_DEMO=1 npm run tauri dev   # avec des manettes simulées
npm run dev                           # interface seule, dans un navigateur, backend simulé
npm run tauri build                   # compiler l'installateur pour ce système
```

À la racine du dépôt :

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

| Dossier | Contenu |
|---|---|
| `crates/dualbridge-core` | Protocoles des manettes, moteur de lumière, mapping, profils. Aucune dépendance au système. |
| `crates/dualbridge-hid` | Détection des manettes, branchement à chaud, fils d'entrée et de sortie par manette, backend simulé |
| `crates/dualbridge-virtual` | Manette Xbox virtuelle (ViGEmBus), HidHide, backend simulé |
| `app/src-tauri` | App de bureau Tauri 2 : fils du moteur (branchements, lumière et état de l'interface), commandes, icône de notification, scripts de l'installateur NSIS |
| `app/ui` | Interface Svelte + TypeScript (français et anglais) |
| `tools` | Scripts qui fabriquent les images des manettes et celles du README |

## Contribuer

Les issues et les pull requests sont les bienvenues. Les mainteneurs ne peuvent pas tester toutes les combinaisons de manettes et de systèmes, donc **les retours de tests sur du vrai matériel sont précieux** : indiquez le modèle de la manette, la connexion (USB ou Bluetooth) et la version de votre système. La [liste de tests matériels](docs/hardware-testing.md) dit quoi essayer, et la [feuille de route](docs/ROADMAP.md) ce qui arrive ensuite (toutes deux en anglais).

## Licence

DualBridge est un logiciel libre sous licence [GPL-3.0](LICENSE).

Les photos des manettes viennent de Wikimedia Commons et gardent leur propre licence : la DualSense par Chris Woodrich ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/deed.fr)), la DualShock 4 et la manette Pro par Evan-Amos (domaine public). Les captures d'écran et les bannières de [`docs/images`](docs/images) montrent ces photos : elles sont donc elles aussi partagées sous CC BY-SA 4.0. Détails dans [`CREDITS.md`](app/ui/src/assets/controllers/CREDITS.md).

DualBridge est un projet indépendant inspiré de DS4Windows, sans lien avec DS4Windows, Sony, Nintendo, Microsoft ou Apple. PlayStation, DualShock et DualSense sont des marques de Sony Interactive Entertainment, Nintendo Switch est une marque de Nintendo, et Xbox est une marque de Microsoft.
