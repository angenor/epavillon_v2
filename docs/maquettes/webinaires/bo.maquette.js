/* Maquette du back-office des webinaires : état d'écran, rendus et graphiques.
   Données d'exemple ; aucun appel réseau hors polices et photos. */
(() => {
  const root = document.documentElement
  const CLES = ['ecran', 'onglet', 'liste', 'seance', 'pmode', 'type', 'recur', 'plateforme', 'teams', 'dialogue']
  new URLSearchParams(location.search).forEach((v, k) => { if (CLES.includes(k)) root.dataset[k] = v })

  const fmt = (n) => n.toLocaleString('fr-FR')
  const pct = (a, b) => Math.round((a / b) * 100)
  const $ = (s) => document.querySelector(s)
  const ONGLET_DEFAUT = { cycle: 'seances', seance: 'apercu', ponctuel: 'apercu' }
  const ONGLETS = { cycle: ['seances', 'contenu', 'panelistes', 'inscrits', 'stats', 'courriels'], seance: ['apercu', 'contenu', 'panelistes', 'inscrits', 'stats', 'courriels'], ponctuel: ['apercu', 'contenu', 'panelistes', 'inscrits', 'stats', 'courriels'] }
  const groupeSeance = () => ({ tenue: 'tenue', 'zoom-avenir': 'avenir', 'zoom-file': 'avenir', 'zoom-echec': 'avenir', 'teams-sans': 'teams', 'teams-importe': 'teams' })[root.dataset.seance]

  /* ------------------------------------------------------------ état */
  function appliquer() {
    const e = root.dataset.ecran
    if (ONGLETS[e] && !ONGLETS[e].includes(root.dataset.onglet)) root.dataset.onglet = ONGLET_DEFAUT[e]
    document.querySelectorAll('[data-quand]').forEach((el) => {
      el.hidden = !el.dataset.quand.split(';').every((cond) => {
        const [k, vals] = cond.split('=')
        return vals.split('|').includes(root.dataset[k])
      })
    })
    document.querySelectorAll('[data-k][data-v]').forEach((b) => b.setAttribute('aria-pressed', String(root.dataset[b.dataset.k] === b.dataset.v)))
    document.querySelectorAll('.commandes [data-aller]').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.aller === e)))
    rendre()
  }

  function aller(el) {
    const cible = el.dataset.typeSuite !== undefined && root.dataset.type === 'ponctuel' ? 'ponctuel' : el.dataset.aller
    root.dataset.ecran = cible
    if (el.dataset.etatSeance) root.dataset.seance = el.dataset.etatSeance
    root.dataset.onglet = el.dataset.etatOnglet ?? ONGLET_DEFAUT[cible] ?? root.dataset.onglet
    if (el.dataset.etatListe) root.dataset.liste = el.dataset.etatListe
    root.dataset.tiroir = 'ferme'
    root.dataset.dialogue = 'aucun'
    filtre = 'tous'
    appliquer()
    window.scrollTo({ top: 0 })
  }

  document.addEventListener('click', (e) => {
    const veil = e.target.classList?.contains('veil') ? e.target : null
    if (veil || e.target.closest('button[data-ferme-dialogue]')) { root.dataset.dialogue = 'aucun'; appliquer(); return }

    const a = e.target.closest('[data-aller]')
    if (a) { e.preventDefault(); aller(a); return }

    const kv = e.target.closest('[data-k][data-v]')
    if (kv) {
      e.preventDefault()
      root.dataset[kv.dataset.k] = kv.dataset.v
      if (kv.dataset.k === 'seance' || kv.dataset.k === 'onglet') filtre = 'tous'
      appliquer()
      if (kv.closest('.onglets')) window.scrollTo({ top: Math.min(window.scrollY, document.querySelector('.bande:not([hidden])')?.offsetHeight ?? 0) })
      return
    }
    if (e.target.closest('[data-ouvre]')) { root.dataset.dialogue = e.target.closest('[data-ouvre]').dataset.ouvre; appliquer(); return }
    if (e.target.closest('[data-tiroir-ouvre]')) { root.dataset.tiroir = 'ouvert'; return }
    if (e.target.closest('[data-tiroir-ferme]')) { root.dataset.tiroir = 'ferme'; return }

    const bt = e.target.closest('[data-bascule-table]')
    if (bt) { const t = document.getElementById(bt.dataset.basculeTable); t.hidden = !t.hidden; bt.textContent = t.hidden ? 'Voir en tableau' : 'Masquer le tableau'; return }

    const puce = e.target.closest('[data-puce]')
    if (puce) { filtre = puce.dataset.puce; rendreInscrits(); return }

    const choixLigne = e.target.closest('.selecteur li')
    if (choixLigne) choixLigne.parentElement.querySelectorAll('li').forEach((li) => li.setAttribute('aria-selected', String(li === choixLigne)))

    const seg = e.target.closest('.segmented button:not([data-k]), .langues button, .chips:not(#puces-inscrits) .chip')
    if (seg) seg.parentElement.querySelectorAll('button').forEach((b) => b.setAttribute('aria-pressed', String(b === seg)))
  })
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && root.dataset.dialogue !== 'aucun') { root.dataset.dialogue = 'aucun'; appliquer() } })

  /* ------------------------------------------------------------ séances du cycle */
  const ic = (id) => `<svg class="icon"><use href="#i-${id}"/></svg>`
  const SEANCES = [
    { n: 1, d: '24 sept.', titre: 'Collectivités locales face au changement climatique', cls: 'is-done', flags: [['', `${ic('video')}Teams`], ['', '312 inscrits'], ['warn', `${ic('file')}Rapport de présence à importer`], ['ok', 'Replay publié']], tag: ['done', 'Tenue'], etat: 'teams-sans' },
    { n: 2, d: '29 oct.', titre: 'Justice climatique et inclusion sociale', cls: 'is-done', flags: [['ok', `${ic('check')}Zoom`], ['', '381 inscrits, 224 présents (59 %)'], ['ok', 'Replay publié']], tag: ['done', 'Tenue'], etat: 'tenue', stats: true },
    { n: 3, d: '26 nov.', titre: "Financer l'adaptation à l'échelle locale : l'accès direct aux fonds climat", cls: 'is-next', flags: [['ok', `${ic('check')}Zoom créée`], ['', '212 inscrits'], ['', '4 panélistes'], ['ko', '3 liens en échec']], tag: ['soon', 'À venir'], etat: 'zoom-avenir', deplacer: true },
    { n: 4, d: '17 déc.', titre: 'Après la COP31 : ce que les décisions changent pour les territoires', sous: 'Déplacée du jeu. 31 déc., veille du jour de l\'an', cls: 'is-postponed', flags: [['ok', `${ic('check')}Zoom à jour`], ['', '38 inscrits'], ['warn', 'Lien de panéliste pas encore envoyé']], tag: ['postponed', 'Déplacée'], etat: 'zoom-avenir', deplacer: true },
    { n: 5, d: '28 janv.', titre: 'Titre à venir', flags: [['ok', `${ic('check')}Zoom créée`], ['', 'Inscriptions pas encore ouvertes'], ['warn', 'Aucun panéliste']], tag: ['done', 'Brouillon'], completer: true, deplacer: true },
    { n: 6, d: '25 févr.', titre: 'Titre à venir', flags: [['ok', `${ic('check')}Zoom créée`], ['', 'Inscriptions pas encore ouvertes'], ['warn', 'Aucun panéliste']], tag: ['done', 'Brouillon'], completer: true, deplacer: true },
    { n: '', d: '25 mars', titre: 'Séance retirée', sous: 'La règle la produisait ; le cycle s\'arrête en février.', cls: 'is-removed', flags: [], tag: ['done', 'Retirée'], retiree: true },
  ]
  function rendreSeances() {
    const jour = (d) => (d.includes('janv') || d.includes('févr') || d.includes('mars') ? 'jeu. 2027' : 'jeu.')
    $('#liste-seances').innerHTML = SEANCES.map((s) => `
      <li class="slot ${s.cls ?? ''}">
        <div class="slot-time"><b>${s.d}</b><span>${jour(s.d)}, 10:00 à 11:30, heure de Paris</span></div>
        <div>
          ${s.n ? `<p class="genre">Séance ${s.n}</p>` : ''}
          <h3>${s.etat ? `<a href="#" data-aller="seance" data-etat-seance="${s.etat}">${s.titre}</a>` : s.titre}</h3>
          ${s.sous ? `<p class="sous-l">${s.sous}</p>` : ''}
          <div class="flags">${s.flags.map(([c, t]) => `<span class="${c}">${t}</span>`).join('')}</div>
        </div>
        <div class="slot-acts">
          <span class="tag tag-${s.tag[0]}">${s.tag[1]}</span>
          ${s.etat ? `<a class="btn btn-outline btn-sm" href="#" data-aller="seance" data-etat-seance="${s.etat}">Ouvrir</a>` : ''}
          ${s.stats ? `<a class="btn btn-ghost btn-sm" href="#" data-aller="seance" data-etat-seance="${s.etat}" data-etat-onglet="stats">Statistiques</a>` : ''}
          ${s.completer ? '<button class="btn btn-outline btn-sm" type="button">Compléter</button>' : ''}
          ${s.deplacer ? '<button class="btn btn-ghost btn-sm" type="button" data-ouvre="deplacer">Déplacer</button>' : ''}
          ${s.retiree ? '<button class="btn btn-ghost btn-sm" type="button">Rétablir</button>' : `<button class="menu-btn" type="button" aria-label="Autres actions">${ic('dots')}</button>`}
        </div>
      </li>`).join('')
  }

  /* ------------------------------------------------------------ panélistes */
  const P = {
    aminata: { nom: 'Aminata Diallo', fn: 'Chargée de programme, IFDD', pays: 'Sénégal', photo: 'women/44' },
    bertrand: { nom: 'Bertrand Ndong', fn: "Directeur de l'environnement, ministère de l'Environnement", pays: 'Gabon', photo: 'men/75' },
    fatou: { nom: 'Fatou Sarr', fn: 'Adjointe au maire, ville de Thiès', pays: 'Sénégal', photo: 'women/12' },
    aissatou: { nom: 'Aïssatou Ndiaye', fn: 'Chercheuse, Enda Énergie', pays: 'Sénégal', photo: 'women/68' },
    po: { nom: 'Pierre-Olivier Tremblay', fn: 'Conseiller, Ville de Montréal', pays: 'Canada', photo: 'men/41' },
    mamadou: { nom: 'Mamadou Bah', fn: 'Coordonnateur, Réseau des femmes rurales', pays: 'Guinée', photo: 'men/85' },
    jb: { nom: 'Jean-Baptiste Mbarga', fn: 'Maire, commune de Bangangté', pays: 'Cameroun', photo: 'men/32' },
    sophie: { nom: 'Sophie Lavoie', fn: "Conseillère, Fonds pour l'adaptation", pays: 'Canada', photo: 'women/65' },
    koffi: { nom: 'Koffi Agbodjan', fn: "Directeur, Agence béninoise pour l'environnement", pays: 'Bénin', photo: null },
    hamid: { nom: 'Hamid Ould Ahmed', fn: 'Négociateur, ministère de l\'Environnement', pays: 'Mauritanie', photo: 'men/22' },
    hans: { nom: 'Hans Becker', fn: 'Chef de projet PACO, GIZ', pays: 'Allemagne', photo: 'men/60' },
  }
  const GROUPES = [
    { cle: 'teams', titre: '24 sept.', sujet: 'Collectivités locales face au changement climatique', pans: [['aminata', 'mod', 'Aussi les 29 oct., 26 nov. et 17 déc.'], ['bertrand', 'int'], ['fatou', 'int']] },
    { cle: 'tenue', titre: '29 oct.', sujet: 'Justice climatique et inclusion sociale', pans: [['aminata', 'mod', 'Aussi les 24 sept., 26 nov. et 17 déc.'], ['aissatou', 'int'], ['po', 'int'], ['mamadou', 'int']] },
    { cle: 'avenir', titre: '26 nov.', sujet: "Financer l'adaptation à l'échelle locale", pans: [['aminata', 'mod', 'Aussi les 24 sept., 29 oct. et 17 déc.'], ['jb', 'int'], ['sophie', 'int'], ['koffi', 'int']], lien: true },
    { cle: 'dec', titre: '17 déc.', sujet: 'Après la COP31', pans: [['aminata', 'mod', 'Aussi les 24 sept., 29 oct. et 26 nov.'], ['hamid', 'int', null, true]], lien: true },
    { cle: 'janv', titre: '28 janv.', sujet: 'Titre à venir', pans: [] },
    { cle: 'fevr', titre: '25 févr.', sujet: 'Titre à venir', pans: [] },
  ]
  const PONCTUEL = { titre: 'Réunion du 19 nov.', sujet: 'Réunion des points focaux PACO', pans: [['aminata', 'mod', 'Aussi dans Webinaires PACO'], ['hans', 'int']] }

  const photo = (p) => (p.photo ? `<img src="https://randomuser.me/api/portraits/${p.photo}.jpg" alt="">` : `<span class="sans-photo">${p.nom.split(' ').map((m) => m[0]).join('').slice(0, 2)}</span>`)
  function lignePan([cle, role, aussi, enAttente], lien) {
    const p = P[cle]
    const flags = []
    if (!p.photo) flags.push('<span class="warn">Photo manquante</span>')
    if (lien) flags.push(enAttente ? '<span class="warn">Lien de panéliste pas encore envoyé</span>' : `<span class="ok">${ic('check')}Lien de panéliste envoyé</span>`)
    if (aussi) flags.push(`<span>${aussi}</span>`)
    return `<li class="pan">${ic('grip').replace('class="icon"', 'class="icon poignee"')}${photo(p)}
      <div><h3>${p.nom}</h3><p class="fn">${p.fn}, ${p.pays}</p><div class="flags"><span class="tag ${role === 'mod' ? 'tag-soon' : 'tag-done'}">${role === 'mod' ? 'Modération' : 'Intervention'}</span>${flags.join('')}</div></div>
      <div class="slot-acts"><button class="btn btn-ghost btn-sm" type="button">Modifier</button><button class="menu-btn" type="button" aria-label="Autres actions">${ic('dots')}</button></div></li>`
  }
  function panneauPan(g, titre) {
    return `<section class="panel"><div class="panel-head"><h2>${titre}</h2><span class="count">${g.sujet}</span><button class="btn btn-outline btn-sm" type="button" data-ouvre="panel">${ic('plus')}Ajouter un panéliste</button></div>
      ${g.pans.length ? `<ul>${g.pans.map((x) => lignePan(x, g.lien)).join('')}</ul>` : '<p class="vide-pan">Aucun panéliste pour l\'instant. « Ajouter » propose d\'abord les personnes déjà invitées.</p>'}</section>`
  }
  function rendrePanelistes() {
    const e = root.dataset.ecran
    const zone = $('#groupes-panelistes')
    if (e === 'cycle') zone.innerHTML = GROUPES.map((g) => panneauPan(g, `Séance du ${g.titre}`)).join('')
    else if (e === 'seance') { const g = GROUPES.find((x) => x.cle === groupeSeance()); zone.innerHTML = panneauPan(g, 'Panélistes de la séance') }
    else zone.innerHTML = panneauPan(PONCTUEL, 'Panélistes')
  }
  function rendreMiniPan() {
    const g = root.dataset.ecran === 'ponctuel' ? PONCTUEL : GROUPES.find((x) => x.cle === groupeSeance())
    $('#mini-pan').innerHTML = g.pans.map(([cle, role]) => {
      const p = P[cle]
      return `<li>${p.photo ? `<img src="https://randomuser.me/api/portraits/${p.photo}.jpg" alt="">` : '<img alt="" style="background:var(--color-surface-sunken)">'}<span><b>${p.nom}</b><small>${role === 'mod' ? 'Modération' : 'Intervention'}${p.photo ? '' : ' ; <span class="warn">photo manquante</span>'}</small></span></li>`
    }).join('')
  }

  /* ------------------------------------------------------------ inscrits */
  // [nom, courriel, organisation, pays, inscrit le, origine, lien, déjà venu, minutes en octobre (null = absent)]
  const ZOOM = [
    ['Mariam Ouédraogo', 'm.ouedraogo@koudougou.example', 'Commune de Koudougou', 'Burkina Faso', '11 nov.', 'Courriel', 'ouvert', true, 88],
    ['Yves Tchoumi', 'y.tchoumi@univ-dschang.example', 'Université de Dschang', 'Cameroun', '11 nov.', 'LinkedIn', 'envoye', false, 41],
    ['Nadège Kouassi', 'n.kouassi@environnement.example', "Ministère de l'Environnement", "Côte d'Ivoire", '10 nov.', 'WhatsApp', 'ouvert', true, 76],
    ['Ousmane Faye', 'o.faye@enda.example', 'Enda Énergie', 'Sénégal', '10 nov.', 'Courriel', 'echec', true, null],
    ['Claire Rakotomalala', 'c.rakoto@analamanga.example', 'Région Analamanga', 'Madagascar', '9 nov.', 'Site du ePavillon', 'ouvert', false, 90],
    ['Hamza El Idrissi', 'h.elidrissi@ame.example', "Agence marocaine de l'efficacité énergétique", 'Maroc', '8 nov.', 'Partenaires', 'envoye', false, 12],
    ['Rachel Mukendi', 'r.mukendi@kinshasa.example', 'Hôtel de ville de Kinshasa', 'RD Congo', '6 nov.', 'Courriel', 'echec', true, null],
    ['Aïcha Mahamadou', 'a.mahamadou@niamey.example', 'Ville de Niamey', 'Niger', '4 nov.', 'Courriel', 'echec', true, 63],
  ]
  // [nom, courriel, organisation, pays, inscrit le, origine, a rejoint la page, minutes (null = absent)]
  const TEAMS = [
    ['Bintou Coulibaly', 'b.coulibaly@sikasso.example', 'Conseil régional de Sikasso', 'Mali', '23 sept.', 'Courriel', true, 84],
    ['Patrice Nzé', 'p.nze@gabon-env.example', "Direction générale de l'environnement", 'Gabon', '22 sept.', 'Partenaires', true, 72],
    ['Lina Haddad', 'l.haddad@sfax.example', 'Municipalité de Sfax', 'Tunisie', '21 sept.', 'LinkedIn', false, null],
    ['Moussa Diop', 'm.diop@medd.example', 'MEDD Sénégal', 'Sénégal', '20 sept.', 'WhatsApp', true, 31],
    ['Estelle Hounkpè', 'e.hounkpe@abe.example', "Agence béninoise pour l'environnement", 'Bénin', '18 sept.', 'Courriel', true, 90],
    ['Didier Kabongo', 'd.kabongo@unikin.example', 'Université de Kinshasa', 'RD Congo', '15 sept.', 'Site du ePavillon', true, null],
    ['Sylvie Ango', 's.ango@yaounde.example', 'Communauté urbaine de Yaoundé', 'Cameroun', '10 sept.', 'Courriel', false, null],
    ['Komlan Amegah', 'k.amegah@togo-communes.example', 'Union des communes du Togo', 'Togo', '3 sept.', 'Courriel', true, 66],
  ]
  let filtre = 'tous'
  const duree = (m) => (m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')}`)
  const barre = (m) => `<span class="presence-barre"><i style="--p:${Math.min(100, Math.round((m / 90) * 100))}%"></i>${duree(m)}</span>`
  const envoyer = (t) => `<button class="btn btn-ghost btn-sm" type="button">${ic('send')}${t}</button>`

  function rendreInscrits() {
    const e = root.dataset.ecran
    const v = e === 'ponctuel' ? 'ponctuel' : root.dataset.seance
    let defs
    let lignes
    let ligne
    let col = 'Lien personnel'
    if (v === 'ponctuel') {
      defs = [['tous', 'Tous', 46]]
      lignes = TEAMS.slice(0, 5)
      col = 'Lien du ePavillon'
      ligne = (r) => [r[0], r[1], r[2], r[3], r[4].replace('sept.', 'nov.'), r[5], '<span class="lien-etat envoye">Envoyé</span>', '<span class="muet">après la réunion</span>', envoyer('Renvoyer le lien')]
    } else if (v === 'tenue') {
      defs = [['tous', 'Tous', 381], ['presents', 'Présents', 224], ['absents', 'Absents', 157]]
      lignes = ZOOM.filter((r) => (filtre === 'presents' ? r[8] !== null : filtre === 'absents' ? r[8] === null : true))
      ligne = (r) => [r[0], r[1], r[2], r[3], r[4].replace('nov.', 'oct.'), r[5], '<span class="lien-etat ouvert">Utilisé</span>', r[8] === null ? '<span class="muet">Absent</span>' : barre(r[8]), r[8] === null ? envoyer('Envoyer le replay') : '']
    } else if (v.startsWith('zoom')) {
      defs = [['tous', 'Tous', 212], ['echec', 'Lien en échec', 3], ['revenants', 'Déjà venus au cycle', 96], ['attente', "Liste d'attente", 0]]
      lignes = ZOOM.filter((r) => (filtre === 'echec' ? r[6] === 'echec' : filtre === 'revenants' ? r[7] : filtre !== 'attente'))
      const L = { ouvert: ['ouvert', 'Ouvert'], envoye: ['envoye', 'Envoyé'], echec: ['echec', 'Échec'] }
      ligne = (r) => [r[0], r[1], r[2], r[3], r[4], r[5], `<span class="lien-etat ${L[r[6]][0]}">${L[r[6]][1]}</span>${r[6] === 'echec' ? '<span class="sous-l" style="display:block;font-size:0.74rem">adresse refusée par le destinataire</span>' : ''}`, '<span class="muet">après la séance</span>', envoyer('Renvoyer le lien')]
    } else {
      col = 'Lien du ePavillon'
      if (v === 'teams-sans') {
        defs = [['tous', 'Tous', 312], ['rejoint', 'Ont rejoint la page', 241], ['sans', 'Sans clic', 71]]
        lignes = TEAMS.filter((r) => (filtre === 'rejoint' ? r[6] : filtre === 'sans' ? !r[6] : true))
      } else {
        defs = [['tous', 'Tous', 312], ['presents', 'Présents', 176], ['absents', 'Absents', 136], ['hors', 'Présents non inscrits', 19]]
        lignes = TEAMS.filter((r) => (filtre === 'presents' ? r[7] !== null : filtre === 'absents' ? r[7] === null : filtre !== 'hors'))
      }
      ligne = (r) => [r[0], r[1], r[2], r[3], r[4], r[5], r[6] ? '<span class="lien-etat ouvert">A rejoint la page</span>' : '<span class="lien-etat attente">Pas de clic</span>',
        v === 'teams-sans' ? '<span class="muet">inconnue</span>' : r[7] === null ? '<span class="muet">Absent</span>' : barre(r[7]),
        v === 'teams-sans' ? '' : r[7] === null ? envoyer('Envoyer le replay') : '']
    }
    $('#col-lien').textContent = col
    $('#inscrits-compte').textContent = `${fmt(defs[0][2])} au total`
    $('#puces-inscrits').innerHTML = defs.map(([k, l, n]) => `<button type="button" class="chip" data-puce="${k}" aria-pressed="${filtre === k}">${l}<b>${fmt(n)}</b></button>`).join('')
    $('#corps-inscrits').innerHTML = lignes.length
      ? lignes.map((r) => { const c = ligne(r); return `<tr><td class="p"><b>${c[0]}</b><span>${c[1]}</span></td><td>${c[2]}</td><td>${c[3]}</td><td class="num">${c[4]} 2026</td><td>${c[5]}</td><td>${c[6]}</td><td>${c[7]}</td><td>${c[8]}</td></tr>` }).join('')
      : `<tr><td colspan="8" style="padding:40px 18px;text-align:center;color:var(--color-text-muted)">${filtre === 'attente' ? "Personne en liste d'attente : il reste 88 places." : 'Les 19 présents non inscrits paraissent ici après rapprochement.'}</td></tr>`
    const n = defs.find((d) => d[0] === filtre)[2]
    $('#pagination-txt').textContent = n ? `1 à ${lignes.length} sur ${fmt(n)}` : '0 résultat'
  }

  const CYCLE_INSCRITS = [
    ['Mariam Ouédraogo', 'Commune de Koudougou', 'Burkina Faso', ['i', 'p', 'v', 'v']],
    ['Nadège Kouassi', "Ministère de l'Environnement", "Côte d'Ivoire", ['i', 'p', 'v', '-']],
    ['Ousmane Faye', 'Enda Énergie', 'Sénégal', ['-', 'a', 'v', 'v']],
    ['Bintou Coulibaly', 'Conseil régional de Sikasso', 'Mali', ['i', 'p', '-', '-']],
    ['Estelle Hounkpè', "Agence béninoise pour l'environnement", 'Bénin', ['i', 'p', 'v', 'v']],
    ['Yves Tchoumi', 'Université de Dschang', 'Cameroun', ['-', '-', 'v', '-']],
    ['Lina Haddad', 'Municipalité de Sfax', 'Tunisie', ['i', '-', '-', '-']],
    ['Théo Girard', 'Cités Unies France', 'France', ['-', 'a', '-', '-']],
  ]
  function rendreCycleInscrits() {
    const M = { p: 'present', a: 'absent', i: 'inconnu', v: 'avenir', '-': 'non' }
    const T = { p: 'présent', a: 'inscrit, absent', i: 'inscrit, présence inconnue', v: 'inscrit, à venir', '-': 'non inscrit' }
    $('#corps-cycle').innerHTML = CYCLE_INSCRITS.map(([n, o, p, s]) => {
      const pres = s.filter((x) => x === 'p').length
      const mes = s.filter((x) => x === 'p' || x === 'a').length
      return `<tr><td class="p"><b>${n}</b></td><td>${o}</td><td>${p}</td>${s.map((x) => `<td class="s"><i class="m ${M[x]}" title="${T[x]}" aria-label="${T[x]}"></i></td>`).join('')}<td class="num">${mes ? `${pres} sur ${mes} mesurée${mes > 1 ? 's' : ''}` : '<span class="muet">aucune mesurée</span>'}</td></tr>`
    }).join('')
  }

  /* ------------------------------------------------------------ courriels */
  const COURRIELS = {
    cycle: [
      ['25 nov.', 'Rappel de la séance 3, la veille', '212 inscrits, avec leur lien personnel ; 10:00, heure de Paris', ['soon', 'Programmé']],
      ['11 nov.', 'Liens personnels, séance 3', '212 inscrits ; 3 adresses refusées', ['ko', '3 échecs']],
      ['2 nov.', 'Séance 4 déplacée au 17 déc.', '38 inscrits', ['ok', 'Envoyé']],
      ['30 oct.', 'Replay de la séance 2', '157 inscrits absents', ['ok', 'Envoyé']],
      ['29 oct.', 'Questionnaire de satisfaction, séance 2', '224 présents', ['ok', 'Envoyé']],
      ['15 oct.', 'Annonce de la séance 3', 'Liste de diffusion PACO, 4 210 adresses', ['ok', 'Envoyé']],
    ],
    avenir: [
      ['26 nov.', 'Rappel une heure avant', '9:00, heure de Paris', ['soon', 'Programmé']],
      ['25 nov.', 'Rappel la veille', '10:00, heure de Paris', ['soon', 'Programmé']],
      ['11 nov.', 'Liens personnels', '212 inscrits ; 3 adresses refusées', ['ko', '3 échecs']],
      ['15 oct.', 'Annonce de la séance', 'Liste de diffusion PACO, 4 210 adresses', ['ok', 'Envoyé']],
    ],
    tenue: [
      ['30 oct.', 'Replay', '157 inscrits absents', ['ok', 'Envoyé']],
      ['29 oct.', 'Questionnaire de satisfaction', '224 présents ; 61 réponses', ['ok', 'Envoyé']],
      ['29 oct.', 'Rappel une heure avant', '381 inscrits', ['ok', 'Envoyé']],
      ['14 oct.', 'Liens personnels', '381 inscrits', ['ok', 'Envoyé']],
    ],
    teams: [
      ['25 sept.', 'Replay', '312 inscrits', ['ok', 'Envoyé']],
      ['23 sept.', 'Rappel la veille, avec le lien du ePavillon', '312 inscrits', ['ok', 'Envoyé']],
    ],
    externe: [],
    passerelle: [
      ['18 nov.', 'Rappel la veille, avec le lien du ePavillon', '14:00, heure de Paris', ['soon', 'Programmé']],
      ['5 nov.', 'Liens personnels', '46 inscrits', ['ok', 'Envoyé']],
    ],
  }
  function rendreCourriels() {
    const e = root.dataset.ecran
    const cle = e === 'cycle' ? 'cycle' : e === 'ponctuel' ? root.dataset.pmode : groupeSeance()
    const l = COURRIELS[cle]
    $('#liste-courriels').innerHTML = l.length
      ? l.map(([d, t, s, [c, lb]]) => `<li><time>${d}</time><span><b>${t}</b><small>${s}</small></span><span class="tag tag-${c}">${lb}</span></li>`).join('')
      : '<li style="display:block"><span class="petit muet">Aucun courriel : les inscrits sont dans Microsoft Forms, le ePavillon n\'a pas leurs adresses. Importez l\'export de Forms pour leur écrire d\'ici.</span></li>'
  }

  /* ------------------------------------------------------------ statistiques */
  const BASE = {
    genre: [['Femmes', 318], ['Hommes', 351], ['Autre', 4], ['Non renseigné', 29, 'nr']],
    age: [['Moins de 25 ans', 74], ['25 à 34 ans', 249], ['35 à 44 ans', 198], ['45 à 54 ans', 102], ['55 ans et plus', 47], ['Non renseigné', 32, 'nr']],
    statut: [['Salarié', 398], ['Étudiant', 121], ['Entrepreneur', 63], ['Sans emploi', 41], ['Autre', 38], ['Non renseigné', 41, 'nr']],
    pays: [['Sénégal', 74], ["Côte d'Ivoire", 68], ['Cameroun', 61], ['Bénin', 52], ['Burkina Faso', 47], ['RD Congo', 44], ['Togo', 39], ['Maroc', 33], ['France', 31], ['Madagascar', 28], ['Niger', 26], ['Tunisie', 22], ['autres', 177, 'reste']],
    regions: [["Afrique de l'Ouest", 336], ['Afrique centrale', 158], ['Maghreb', 71], ['Europe', 52], ['Océan Indien', 44], ['Amériques', 31], ['Asie-Pacifique', 10]],
    origine: [["Courriel d'annonce", 362], ['LinkedIn', 171], ['WhatsApp', 138], ['Site du ePavillon', 119], ['Partenaires (GIZ)', 84], ['Lien direct ou inconnu', 69, 'nr']],
  }
  const ORGS = [
    ["Ministère de l'Environnement et du Développement durable", 'Sénégal ; 3 dénominations regroupées', 18, 31, 9],
    ['Université Cheikh Anta Diop', 'Sénégal', 15, 22, 6],
    ['Enda Énergie', 'Sénégal', 12, 19, 7],
    ['GIZ', 'bureaux de 6 pays', 11, 24, 8],
    ["Agence béninoise pour l'environnement", 'Bénin', 10, 17, 6],
    ['Union des communes du Togo', 'Togo', 8, 14, 5],
  ]
  const PORTEE = { cycle: { total: 702, pays: 31, autres: 19 }, tenue: { total: 381, pays: 26, autres: 14 }, avenir: { total: 212, pays: 23, autres: 11 }, teams: { total: 312, pays: 24, autres: 12 } }

  const PROFILS = `
    <div class="grille-stats trois">
      <section class="panel"><div class="panel-head"><h2>Genre</h2></div><div class="panel-corps"><p class="q" data-q="genre"></p><ul class="hbars" data-hbars="genre"></ul></div></section>
      <section class="panel"><div class="panel-head"><h2>Âge</h2></div><div class="panel-corps"><p class="q" data-q="age"></p><ul class="hbars" data-hbars="age"></ul></div></section>
      <section class="panel"><div class="panel-head"><h2>Situation</h2></div><div class="panel-corps"><p class="q" data-q="statut"></p><ul class="hbars" data-hbars="statut"></ul></div></section>
    </div>
    <div class="grille-stats deux" style="margin-top:20px">
      <section class="panel"><div class="panel-head"><h2>Pays</h2></div><div class="panel-corps"><p class="q" data-q="pays"></p><ul class="hbars" data-hbars="pays"></ul><p class="lbl">Par région de l'espace francophone</p><ul class="hbars" data-hbars="regions"></ul></div></section>
      <div class="pile">
        <section class="panel"><div class="panel-head"><h2>Organisations</h2><span class="count">les plus représentées</span></div>
          <p class="q" style="padding:12px 18px 0">Les noms d'une même organisation sont regroupés : « MEDD Sénégal » et « Ministère de l'Environnement du Sénégal » comptent une fois.</p>
          <div class="defile"><table class="t orgs"><thead><tr><th>Organisation</th><th class="num" data-col="a"></th><th class="num" data-col="b"></th></tr></thead><tbody data-orgs></tbody></table></div></section>
        <section class="panel"><div class="panel-head"><h2>Origine des inscriptions</h2></div><div class="panel-corps"><p class="q">D'après le lien de partage utilisé, complété par « Comment avez-vous connu ce webinaire ? ».</p><ul class="hbars" data-hbars="origine"></ul></div></section>
      </div>
    </div>`
  document.querySelectorAll('[data-bloc="profils"]').forEach((b) => { b.innerHTML = PROFILS })

  function reduire(liste, total) {
    const somme = liste.reduce((s, r) => s + r[1], 0)
    const bruts = liste.map((r) => (r[1] * total) / somme)
    const entiers = bruts.map(Math.floor)
    let reste = total - entiers.reduce((s, x) => s + x, 0)
    bruts.map((b, i) => [b - entiers[i], i]).sort((a, b) => b[0] - a[0]).forEach(([, i]) => { if (reste > 0) { entiers[i]++; reste-- } })
    return liste.map((r, i) => [r[0], entiers[i], r[2]])
  }
  function hbars(el, liste, o = {}) {
    const total = o.total ?? liste.reduce((s, r) => s + r[1], 0)
    const max = o.max ?? Math.max(...liste.filter((r) => r[2] !== 'reste').map((r) => r[1]))
    el.innerHTML = liste.map(([l, v, cls, extra]) => {
      const part = o.pourcent ? (extra ?? '') : o.sansPart ? '' : `${pct(v, total)} %`
      const tip = o.pourcent ? `<b>${l}</b>${v} % (${extra})` : `<b>${l}</b>${fmt(v)} ${o.unite ?? 'personnes'}, ${pct(v, total)} %`
      return `<li class="${cls ?? ''}" data-tip="${tip.replace(/"/g, '&quot;')}"><span class="lb">${l}</span><span class="tr"><i style="width:${Math.min(100, (v / max) * 100)}%"></i></span><span class="v"><b>${o.pourcent ? `${v} %` : fmt(v)}</b>${part ? `<span>${part}</span>` : ''}</span></li>`
    }).join('')
  }

  function rendreStats(section, portee) {
    const P = PORTEE[portee]
    const liste = (cle) => (portee === 'cycle' ? BASE[cle] : reduire(BASE[cle], P.total))
    section.querySelectorAll('[data-hbars]').forEach((ul) => {
      const cle = ul.dataset.hbars
      if (cle === 'duree') return hbars(ul, portee === 'teams' ? [['Moins de 15 min', 17], ['15 à 45 min', 39], ['45 à 75 min', 52], ['Plus de 75 min', 68]] : [['Moins de 15 min', 21], ['15 à 45 min', 38], ['45 à 75 min', 61], ['Plus de 75 min', 104]], { unite: 'présents' })
      if (cle === 'presence-profil') return hbars(ul, portee === 'teams' ? [['Salarié', 60, '', '106 sur 177'], ['Étudiant', 46, '', '25 sur 54'], ['Entrepreneur', 54, '', '15 sur 28'], ['Sans emploi', 44, '', '8 sur 18'], ['Autre', 53, '', '9 sur 17']] : [['Salarié', 63, '', '130 sur 207'], ['Étudiant', 48, '', '32 sur 66'], ['Entrepreneur', 56, '', '19 sur 34'], ['Sans emploi', 45, '', '10 sur 22'], ['Autre', 52, '', '16 sur 31']], { pourcent: true, max: 100 })
      if (cle === 'replay') return hbars(ul, [['24 sept.', 412], ['29 oct.', 268]], { unite: 'vues', sansPart: true })
      if (cle === 'origine') return hbars(ul, portee === 'cycle' ? BASE.origine : reduire(BASE.origine, P.total), { unite: 'inscriptions' })
      let l = liste(cle)
      if (cle === 'pays') l = l.map((r) => (r[2] === 'reste' ? [`${P.autres} autres pays`, r[1], 'reste'] : r))
      hbars(ul, l, { total: P.total })
    })
    const val = (cle, nom) => liste(cle).find((r) => r[0] === nom)[1]
    const rep = (cle) => P.total - val(cle, 'Non renseigné')
    const top = liste('pays').filter((r) => r[2] !== 'reste').reduce((a, r) => a + r[1], 0)
    const Q = {
      genre: `<b>${pct(val('genre', 'Femmes'), rep('genre'))} % de femmes</b> parmi les réponses ; ${val('genre', 'Non renseigné')} sans réponse.`,
      age: `<b>${pct(val('age', 'Moins de 25 ans') + val('age', '25 à 34 ans'), rep('age'))} % ont moins de 35 ans</b>, sur ${fmt(rep('age'))} réponses.`,
      statut: `<b>${pct(val('statut', 'Salarié'), rep('statut'))} % sont salariés</b>, ${pct(val('statut', 'Étudiant'), rep('statut'))} % étudiants.`,
      pays: `${P.pays} pays ; les 12 premiers rassemblent ${pct(top, P.total)} % des ${portee === 'cycle' ? 'personnes inscrites' : 'inscrits'}.`,
    }
    section.querySelectorAll('[data-q]').forEach((p) => { p.innerHTML = Q[p.dataset.q] })
    const presence = portee === 'tenue' || portee === 'teams' && root.dataset.seance === 'teams-importe'
    const [ca, cb] = portee === 'cycle' ? ['Personnes', 'Inscriptions'] : ['Inscrits', presence ? 'Présents' : '']
    section.querySelector('[data-col="a"]').textContent = ca
    section.querySelector('[data-col="b"]').textContent = cb
    const ratio = P.total / 702
    section.querySelector('[data-orgs]').innerHTML = ORGS.map(([n, d, pers, insc, pres]) => {
      const p = portee === 'cycle' ? pers : Math.max(2, Math.round(pers * ratio * 1.1))
      const b = portee === 'cycle' ? insc : presence ? Math.min(p, pres) : ''
      return `<tr><td>${n}<small>${d}</small></td><td class="num">${p}</td><td class="num">${b}</td></tr>`
    }).join('')

    requestAnimationFrame(() => {
      const g = (k) => section.querySelector(`[data-graph="${k}"]`)
      if (portee === 'cycle') { grapheSeances(g('seances')); grapheRythme(g('rythme')) }
      else { grapheRythmeSeance(g('rythme-seance'), portee); if (portee === 'tenue') grapheConnexions(g('connexions')) }
    })
  }

  /* ------------------------------------------------------------ SVG */
  const NS = 'http://www.w3.org/2000/svg'
  function s(tag, attrs = {}, parent) { const el = document.createElementNS(NS, tag); Object.entries(attrs).forEach(([k, v]) => el.setAttribute(k, v)); if (parent) parent.appendChild(el); return el }
  function t(parent, x, y, txt, attrs = {}) { const el = s('text', { x, y, ...attrs }, parent); el.textContent = txt; return el }

  const BARRES = [
    { n: 1, d: '24 sept.', pl: 'Teams', ins: 312, pres: null, etat: 'tenue', cible: 'teams-sans', titre: 'Collectivités locales' },
    { n: 2, d: '29 oct.', pl: 'Zoom', ins: 381, pres: 224, etat: 'tenue', cible: 'tenue', titre: 'Justice climatique et inclusion sociale' },
    { n: 3, d: '26 nov.', pl: 'Zoom', ins: 212, etat: 'encours', cible: 'zoom-avenir', titre: "Financer l'adaptation à l'échelle locale" },
    { n: 4, d: '17 déc.', pl: 'Zoom', ins: 38, etat: 'encours', titre: 'Après la COP31' },
    { n: 5, d: '28 janv.', pl: 'Zoom', ins: null, etat: 'ferme', titre: 'Titre à venir' },
    { n: 6, d: '25 févr.', pl: 'Zoom', ins: null, etat: 'ferme', titre: 'Titre à venir' },
  ]
  function grapheSeances(zone) {
    const W = zone.clientWidth
    const H = 300
    const m = { l: 36, r: 8, t: 30, b: 46 }
    const iw = W - m.l - m.r
    const ih = H - m.t - m.b
    const y = (v) => m.t + ih - (v / 400) * ih
    const svg = s('svg', { width: W, height: H, role: 'img', 'aria-label': 'Inscrits et présents par séance : septembre 312 inscrits, présence inconnue ; octobre 381 inscrits, 224 présents, 59 % ; novembre 212 inscrits à ce jour ; décembre 38.' })
    const p = s('pattern', { id: 'hach', width: 6, height: 6, patternUnits: 'userSpaceOnUse', patternTransform: 'rotate(45)' }, s('defs', {}, svg))
    s('rect', { width: 6, height: 6, fill: 'var(--card)' }, p)
    s('line', { x1: 0, y1: 0, x2: 0, y2: 6, stroke: 'var(--chart-hatch)', 'stroke-width': 1.5 }, p)
    ;[0, 100, 200, 300, 400].forEach((v) => { s('line', { x1: m.l, x2: W - m.r, y1: y(v), y2: y(v), class: v ? 'grille' : 'base' }, svg); t(svg, m.l - 6, y(v) + 4, fmt(v), { 'text-anchor': 'end' }) })
    const bande = iw / BARRES.length
    const bw = Math.min(64, bande * 0.62)
    const pw = bw * 0.58
    const etroit = W < 520
    BARRES.forEach((b, i) => {
      const cx = m.l + bande * i + bande / 2
      const g = s('g', {}, svg)
      if (b.ins) {
        const enCours = b.etat === 'encours'
        s('rect', { x: cx - bw / 2, y: y(b.ins), width: bw, height: y(0) - y(b.ins), rx: 4, fill: enCours ? 'var(--card)' : 'var(--chart-total)', stroke: 'var(--chart-total-line)', 'stroke-width': enCours ? 1.5 : 1, 'stroke-dasharray': enCours ? '4 3' : 'none' }, g)
        t(g, cx, y(b.ins) - 8, enCours && !etroit ? `${fmt(b.ins)} à ce jour` : fmt(b.ins), { 'text-anchor': 'middle', class: 'val' })
        if (b.pres) {
          s('rect', { x: cx - pw / 2, y: y(b.pres), width: pw, height: y(0) - y(b.pres), rx: 3, fill: 'var(--chart-measure)' }, g)
          const l = t(g, cx, etroit ? y(b.pres) - 6 : y(b.pres) + 20, `${pct(b.pres, b.ins)} %`, { 'text-anchor': 'middle', class: 'val' })
          if (!etroit) l.style.fill = '#fff'
        } else if (b.etat === 'tenue') {
          s('rect', { x: cx - pw / 2, y: y(b.ins) + 6, width: pw, height: y(0) - y(b.ins) - 6, rx: 3, fill: 'url(#hach)', stroke: 'var(--chart-hatch)' }, g)
          const q = t(g, cx, y(b.ins / 2), '?', { 'text-anchor': 'middle', class: 'val' }); q.style.fontSize = '22px'
        }
      } else t(g, cx, y(0) - 10, etroit ? 'fermées' : 'pas encore ouvertes', { 'text-anchor': 'middle' })
      t(g, cx, H - m.b + 18, etroit ? `${b.n}` : `${b.n}. ${b.d}`, { 'text-anchor': 'middle', class: b.n === 3 ? 'fort' : '' })
      t(g, cx, H - m.b + 34, etroit ? b.d : b.pl, { 'text-anchor': 'middle' })
      const tip = b.ins ? `<b>${b.n}. ${b.titre}</b>jeu. ${b.d}, ${b.pl}<br>${fmt(b.ins)} inscrits${b.etat === 'encours' ? ' à ce jour' : ''}${b.pres ? `<br>${fmt(b.pres)} présents, ${pct(b.pres, b.ins)} %` : b.etat === 'tenue' ? '<br>Présence inconnue : rapport Teams non importé' : ''}${b.cible ? '<br>Cliquer pour ses statistiques' : ''}` : `<b>${b.n}. ${b.titre}</b>Inscriptions pas encore ouvertes`
      const hit = s('rect', { x: cx - bande / 2, y: m.t - 20, width: bande, height: ih + 20, fill: 'transparent', 'data-tip': tip }, g)
      if (b.cible) { hit.setAttribute('data-aller', 'seance'); hit.setAttribute('data-etat-seance', b.cible); hit.setAttribute('data-etat-onglet', 'stats'); hit.setAttribute('data-lien', '') }
    })
    const xa = m.l + bande * 2
    s('line', { x1: xa, x2: xa, y1: m.t - 18, y2: y(0), stroke: 'var(--color-border-strong)', 'stroke-dasharray': '2 3' }, svg)
    t(svg, xa + 6, m.t - 8, "aujourd'hui")
    zone.replaceChildren(svg)
  }

  function courbe(points, jusqua = 0) {
    const out = []
    for (let j = -30; j <= jusqua; j++) {
      const k = points.findIndex(([x]) => x >= j)
      const [x1, v1] = points[Math.max(0, k - 1)]
      const [x2, v2] = points[k]
      out.push([j, x2 === x1 ? v2 : Math.round(v1 + ((v2 - v1) * (j - x1)) / (x2 - x1))])
    }
    return out
  }
  const RYTHME = {
    sept: courbe([[-30, 0], [-28, 4], [-25, 40], [-21, 95], [-14, 131], [-7, 198], [-3, 250], [-1, 288], [0, 312]]),
    oct: courbe([[-30, 0], [-28, 22], [-22, 30], [-21, 112], [-18, 140], [-14, 168], [-7, 247], [-6, 286], [-3, 318], [-1, 360], [0, 381]]),
    nov: courbe([[-30, 0], [-28, 35], [-22, 48], [-21, 140], [-18, 178], [-14, 212]], -14),
  }

  function grapheLignes(zone, series, o) {
    const W = zone.clientWidth
    const H = o.h ?? 270
    const m = { l: 40, r: o.droite ?? 64, t: 24, b: 34 }
    const iw = W - m.l - m.r
    const ih = H - m.t - m.b
    const [x0, x1] = o.x
    const x = (v) => m.l + ((v - x0) / (x1 - x0)) * iw
    const y = (v) => m.t + ih - (v / o.max) * ih
    const svg = s('svg', { width: W, height: H, role: 'img', 'aria-label': o.resume })
    o.ticksY.forEach((v) => { s('line', { x1: m.l, x2: W - m.r, y1: y(v), y2: y(v), class: v ? 'grille' : 'base' }, svg); t(svg, m.l - 6, y(v) + 4, fmt(v), { 'text-anchor': 'end' }) })
    o.ticksX.forEach(([v, l]) => t(svg, x(v), H - m.b + 18, l, { 'text-anchor': 'middle' }))
    ;(o.annotations ?? []).forEach(([v, l]) => { s('line', { x1: x(v), x2: x(v), y1: m.t, y2: y(0), stroke: 'var(--color-border)', 'stroke-dasharray': '2 3' }, svg); t(svg, x(v) + 4, m.t + 2, l) })
    series.forEach((se) => {
      if (se.aire) s('path', { d: `M${x(se.pts[0][0])},${y(0)} ${se.pts.map(([a, b]) => `L${x(a)},${y(b)}`).join(' ')} L${x(se.pts.at(-1)[0])},${y(0)} Z`, fill: 'var(--chart-total)' }, svg)
      s('path', { d: se.pts.map(([a, b], i) => `${i ? 'L' : 'M'}${x(a)},${y(b)}`).join(' '), fill: 'none', stroke: se.couleur, 'stroke-width': se.epais ?? 2, 'stroke-linejoin': 'round', 'stroke-linecap': 'round' }, svg)
      const [lx, ly] = se.pts.at(-1)
      if (se.fin) { s('circle', { cx: x(lx), cy: y(ly), r: 4.5, fill: se.couleur, stroke: 'var(--card)', 'stroke-width': 2 }, svg); t(svg, x(lx) + 8, y(ly) + 4, se.fin, { class: se.fort ? 'fort' : '' }) }
    })
    ;(o.points ?? []).forEach(([a, b, l]) => { s('circle', { cx: x(a), cy: y(b), r: 4.5, fill: 'var(--chart-measure)', stroke: 'var(--card)', 'stroke-width': 2 }, svg); t(svg, x(a) + 8, y(b) - 6, l, { class: 'fort' }) })
    const vline = s('line', { y1: m.t, y2: y(0), stroke: 'var(--color-text-muted)', visibility: 'hidden' }, svg)
    const zs = s('rect', { x: m.l, y: m.t, width: iw, height: ih, fill: 'transparent' }, svg)
    zs.addEventListener('mousemove', (e) => {
      const r = svg.getBoundingClientRect()
      const v = Math.round(x0 + ((e.clientX - r.left - m.l) / iw) * (x1 - x0))
      vline.setAttribute('x1', x(v)); vline.setAttribute('x2', x(v)); vline.setAttribute('visibility', 'visible')
      const l = series.map((se) => { const p = se.pts.find(([a]) => a === v); return p ? `${se.nom} : ${fmt(p[1])}` : null }).filter(Boolean)
      montrer(`<b>${o.libX(v)}</b>${l.join('<br>') || 'pas de donnée'}`, e.clientX, e.clientY)
    })
    zs.addEventListener('mouseleave', () => { vline.setAttribute('visibility', 'hidden'); cacher() })
    zone.replaceChildren(svg)
  }
  const AXE_J = { x: [-30, 0], max: 400, ticksY: [0, 100, 200, 300, 400], ticksX: [[-30, 'J-30'], [-21, 'J-21'], [-14, 'J-14'], [-7, 'J-7'], [0, 'J']], libX: (v) => (v ? `J${v}` : 'Jour J') }

  function grapheRythme(zone) {
    const e = zone.clientWidth < 520
    grapheLignes(zone, [
      { nom: 'Septembre', pts: RYTHME.sept, couleur: 'var(--chart-context-soft)', fin: e ? '' : '312 sept.' },
      { nom: 'Octobre', pts: RYTHME.oct, couleur: 'var(--chart-context)', fin: e ? '' : '381 oct.' },
      { nom: 'Novembre', pts: RYTHME.nov, couleur: 'var(--chart-measure)', epais: 3, fin: '212', fort: true },
    ], { ...AXE_J, annotations: [[-21, e ? 'annonce' : "courriel d'annonce"]], droite: e ? 36 : 64, resume: "Inscriptions cumulées avant chaque séance. À J-14, novembre compte 212 inscrits, contre 168 en octobre et 131 en septembre." })
  }
  function grapheRythmeSeance(zone, portee) {
    const e = zone.clientWidth < 520
    if (portee === 'avenir') {
      return grapheLignes(zone, [
        { nom: 'Octobre', pts: RYTHME.oct, couleur: 'var(--chart-context)', fin: e ? '' : '381 oct.' },
        { nom: 'Novembre', pts: RYTHME.nov, couleur: 'var(--chart-measure)', epais: 3, fin: '212', fort: true },
      ], { ...AXE_J, h: 240, annotations: [[-21, 'annonce']], droite: e ? 36 : 64, resume: 'Inscriptions cumulées : novembre a 212 inscrits à J-14, octobre en avait 168.' })
    }
    const sept = portee === 'teams'
    grapheLignes(zone, [{ nom: sept ? 'Septembre' : 'Octobre', pts: sept ? RYTHME.sept : RYTHME.oct, couleur: 'var(--chart-measure)', epais: 2.5, fin: sept ? '312' : '381', fort: true }],
      { ...AXE_J, h: 240, droite: 40, annotations: sept ? [[-28, 'annonce'], [-7, 'relance']] : [[-21, 'annonce'], [-6, 'relance']], resume: sept ? 'Inscriptions cumulées avant la séance de septembre : 312 au jour J.' : "Inscriptions cumulées avant la séance d'octobre : 381 au jour J." })
  }
  function grapheConnexions(zone) {
    const cles = [[0, 38], [3, 96], [8, 152], [15, 181], [24, 198], [35, 190], [50, 184], [55, 171], [62, 176], [75, 158], [85, 129], [89, 96], [92, 28], [96, 6], [100, 0]]
    const pts = []
    for (let mn = 0; mn <= 100; mn++) {
      const k = cles.findIndex(([a]) => a >= mn)
      const [a1, b1] = cles[Math.max(0, k - 1)]
      const [a2, b2] = cles[k]
      const base = a2 === a1 ? b2 : b1 + ((b2 - b1) * (mn - a1)) / (a2 - a1)
      pts.push([mn, Math.max(0, Math.round(base + (mn > 2 && mn < 90 ? Math.sin(mn * 1.7) * 3 : 0)))])
    }
    pts[24][1] = 198
    const h = (mn) => `${10 + Math.floor(mn / 60)}:${String(mn % 60).padStart(2, '0')}`
    const e = zone.clientWidth < 520
    grapheLignes(zone, [{ nom: 'Connectés', pts, couleur: 'var(--chart-measure)', aire: true }], {
      x: [0, 100], max: 220, ticksY: [0, 50, 100, 150, 200],
      ticksX: e ? [[0, '10:00'], [60, '11:00'], [90, '11:30']] : [[0, '10:00'], [30, '10:30'], [60, '11:00'], [90, '11:30']],
      annotations: e ? [[55, 'questions']] : [[10, 'interventions'], [55, 'questions du public']],
      points: [[24, 198, '198 à 10:24']], libX: (v) => `${h(v)}, heure de Paris`, droite: 16,
      resume: "Personnes connectées minute par minute le 29 octobre : pic de 198 à 10:24, heure de Paris, puis départs à partir de 11:15.",
    })
  }


  /* ------------------------------------------------------------ contenu : les blocs de la page PACO */
  const CONTENU = {
    seance: {
      objectifs: [
        "Présenter les rôles, responsabilités et leviers d'action des collectivités locales dans l'adaptation climatique.",
        "Mettre en lumière des expériences réussies de planification et de financement territorial de l'adaptation.",
        'Identifier les besoins en renforcement de capacités, en financement et en outils de gouvernance locale.',
        "Présenter des démarches innovantes de financement de l'adaptation à l'échelle locale.",
      ],
      themes: [
        ['Gouvernance locale', 'Contribution des collectivités à la mise en œuvre des CDN, PNA et politiques sectorielles.'],
        ['Planification territoriale', 'Diagnostics territoriaux, gestion des risques climatiques et infrastructures résilientes.'],
        ['Financement local', 'Accès aux fonds internationaux, budgets verts, fiscalité locale et partenariats public-privé.'],
        ['Études de cas', "Expériences de communes rurales et urbaines : gestion de l'eau, agriculture résiliente, solutions fondées sur la nature."],
      ],
      general: "Renforcer les capacités des collectivités locales pour planifier, financer et mettre en œuvre des actions d'adaptation au changement climatique.",
      contexte: 'Dans les pays francophones, les collectivités décentralisées jouent un rôle stratégique dans la mise en œuvre concrète des politiques d\'adaptation…',
    },
    ponctuel: {
      objectifs: ["Partager l'avancement des plans d'action nationaux.", 'Recenser les besoins d\'appui des pays.', 'Arrêter les thèmes des webinaires de 2027.'],
      themes: [["Tour d'horizon des pays", 'Chaque point focal présente en cinq minutes les avancées et les blocages.'], ['Programmation 2027', 'Choix des thèmes et des pays invités pour les prochains webinaires.']],
      general: 'Faire le point sur les plans d\'action nationaux et arrêter la programmation des webinaires de 2027.',
      contexte: 'Chaque trimestre, les points focaux nationaux du programme PACO font le point sur l\'avancement des plans d\'action…',
    },
  }
  const PUBLICS = ['Collectivités locales', 'Institutions publiques', 'Société civile', 'Jeunes leaders', 'Universitaires et chercheurs', 'Bailleurs de fonds', 'Médias']
  const PUBLICS_PONCTUEL = ['Points focaux nationaux', 'Équipe PACO de la GIZ', "Équipe de l'IFDD"]
  const retirer = (q) => `<button class="icone-btn nu" type="button" aria-label="Retirer ${q}">${ic('x')}</button>`
  const poignee = () => ic('grip').replace('class="icon"', 'class="icon poignee"')
  function rendreContenu() {
    const e = root.dataset.ecran
    const c = e === 'ponctuel' ? CONTENU.ponctuel : CONTENU.seance
    const publics = e === 'ponctuel' ? PUBLICS_PONCTUEL : PUBLICS
    if (e !== 'cycle') {
      $('#c-objectifs').innerHTML = c.objectifs.map((o, i) => `<div class="l">${poignee()}<textarea class="saisie ligne" rows="2" aria-label="Objectif spécifique ${i + 1}">${o}</textarea>${retirer(`l'objectif ${i + 1}`)}</div>`).join('') + `<button class="more" type="button">${ic('plus')}Ajouter un objectif spécifique</button>`
      $('#c-themes').innerHTML = c.themes.map(([t, d], i) => `<div class="theme">${poignee()}<div><input class="saisie fort" value="${t}" aria-label="Thème ${i + 1}, titre"><textarea class="saisie ligne" rows="2" aria-label="Thème ${i + 1}, phrase">${d}</textarea></div>${retirer(`le thème ${i + 1}`)}</div>`).join('') + `<button class="more" type="button">${ic('plus')}Ajouter un thème</button>`
      const g = e === 'ponctuel' ? PONCTUEL : GROUPES.find((x) => x.cle === groupeSeance())
      $('#c-visages').innerHTML = g.pans.map(([k]) => (P[k].photo ? `<img src="https://randomuser.me/api/portraits/${P[k].photo}.jpg" alt="">` : '')).join('') + `<span>${g.pans.length} panélistes : ${g.pans.map(([k]) => P[k].nom).join(', ')}</span>`
    }
    $('#c-publics').innerHTML = publics.map((x) => `<span class="jeton">${x}<button type="button" aria-label="Retirer ${x}">✕</button></span>`).join('') + '<input class="saisie-jeton" placeholder="Ajouter un public" aria-label="Ajouter un public">'

    const seance = e === 'seance'
    const gs = groupeSeance()
    const titre = e === 'cycle' ? 'Webinaires PACO' : e === 'ponctuel' ? 'Réunion des points focaux PACO' : { tenue: 'Justice climatique et inclusion sociale', avenir: "Financer l'adaptation à l'échelle locale", teams: 'Collectivités locales face au changement climatique' }[gs]
    const sous = e === 'cycle' ? "Priorités d'adaptation en Afrique centrale et de l'Ouest" : e === 'ponctuel' ? "Point d'étape trimestriel du programme" : { tenue: "Pour une adaptation qui n'oublie personne", avenir: "Fonds pour l'adaptation, Fonds vert : ce qui marche pour les communes", teams: "Gouvernance, planification et financements pour l'adaptation" }[gs]
    const edition = seance ? { tenue: 'Équité et inclusion', avenir: 'Finance climat', teams: 'Sociétés et communautés' }[gs] : e === 'ponctuel' ? 'Coordination du programme' : ''
    const serie = seance ? { tenue: 2, avenir: 3, teams: 1 }[gs] : null
    const date = seance ? { tenue: '29 octobre 2026', avenir: '26 novembre 2026', teams: '24 septembre 2026' }[gs] : e === 'ponctuel' ? '19 novembre 2026' : 'Le dernier jeudi du mois'
    const heure = e === 'ponctuel' ? '14:00 à 15:30, heure de Paris' : '10:00 à 11:30, heure de Paris'
    const g = e === 'cycle' ? null : e === 'ponctuel' ? PONCTUEL : GROUPES.find((x) => x.cle === gs)
    $('#c-apercu').innerHTML = `
      <img src="../../../frontend/public/mocks/covers/cycle-paco-32-9.jpg" alt="">
      <div class="c">
        ${serie ? `<span class="tag tag-soon">Série n° ${serie}</span>` : ''}
        ${edition ? `<span class="ap-edition">${edition}</span>` : ''}
        <h4>${titre}</h4><p class="ap-sous">${sous}</p>
        <p class="ap-reperes"><span>${date}</span><span>${heure}</span><span>En ligne</span><span>Français</span></p>
        ${e === 'cycle' ? '<p class="ap-note">Contexte, objectifs et contenu : sur la page de chaque séance.</p>' : `
        <p class="ap-titre">Contexte</p><p class="ap-texte">${c.contexte}</p>
        <p class="ap-titre">Objectifs</p><p class="ap-general">${c.general}</p><p class="ap-texte">+ ${c.objectifs.length} objectifs spécifiques</p>
        <p class="ap-titre">Contenu et axes thématiques</p><p class="ap-texte">${c.themes.map(([t]) => t).join(', ')}</p>`}
        <p class="ap-titre">Public cible</p><p class="ap-publics">${publics.slice(0, 4).map((x) => `<span>${x}</span>`).join('')}${publics.length > 4 ? `<span>+${publics.length - 4}</span>` : ''}</p>
        ${g ? `<p class="ap-titre">Panélistes</p><p class="visages">${g.pans.map(([k]) => (P[k].photo ? `<img src="https://randomuser.me/api/portraits/${P[k].photo}.jpg" alt="">` : '')).join('')}</p>` : ''}
        <p class="ap-titre">Partenaires</p><p class="ap-logos"><span>IFDD</span><span>GIZ</span>${e === 'ponctuel' ? '' : '<span>AIMF</span>'}</p>
        <span class="btn btn-primary btn-sm">S'inscrire</span>
      </div>`
  }

  /* ------------------------------------------------------------ rendu de l'écran */
  function rendre() {
    const e = root.dataset.ecran
    const o = root.dataset.onglet
    if (e === 'cycle' && o === 'seances') rendreSeances()
    if (['cycle', 'seance', 'ponctuel'].includes(e) && o === 'panelistes') rendrePanelistes()
    if (['seance', 'ponctuel'].includes(e) && o === 'apercu') rendreMiniPan()
    if (['seance', 'ponctuel'].includes(e) && o === 'inscrits') rendreInscrits()
    if (e === 'cycle' && o === 'inscrits') rendreCycleInscrits()
    if (['cycle', 'seance', 'ponctuel'].includes(e) && o === 'courriels') rendreCourriels()
    if (['cycle', 'seance', 'ponctuel'].includes(e) && o === 'contenu') rendreContenu()
    if (e === 'cycle' && o === 'stats') rendreStats($('[data-stats="cycle"]'), 'cycle')
    if (e === 'seance' && o === 'stats') rendreStats($('[data-stats="seance"]'), groupeSeance())
  }

  const bulle = $('#bulle')
  function montrer(html, x, y) {
    bulle.innerHTML = html
    bulle.hidden = false
    const r = bulle.getBoundingClientRect()
    bulle.style.left = `${Math.max(8, x + 14 + r.width > innerWidth ? x - r.width - 14 : x + 14)}px`
    bulle.style.top = `${Math.max(8, y - r.height - 10)}px`
  }
  function cacher() { bulle.hidden = true }
  document.addEventListener('mousemove', (ev) => {
    const el = ev.target.closest?.('[data-tip]')
    if (el) montrer(el.getAttribute('data-tip'), ev.clientX, ev.clientY)
    else if (!ev.target.closest?.('svg')) cacher()
  })
  let minuterie
  addEventListener('resize', () => { clearTimeout(minuterie); minuterie = setTimeout(() => { if (root.dataset.onglet === 'stats') rendre() }, 150) })

  appliquer()
})()
