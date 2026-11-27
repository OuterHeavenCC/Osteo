// Modèle de facture (note d'honoraires) et d'avoir.
//
// Les données arrivent de Rust en JSON dans `sys.inputs.data` (voir
// src/pdf.rs, structure `InvoiceDoc`). Les montants et dates sont déjà mis
// en forme côté Rust : ce fichier ne s'occupe que de la mise en page.
//
// Les valeurs insérées avec `#d.xxx` sont du texte brut : un patient nommé
// « *Martin* » s'affichera tel quel, sans être interprété comme du gras.

#let d = json(bytes(sys.inputs.data))
#let muted = luma(95)

#set document(title: d.title + " " + d.number, author: d.issuer.name)
#set page(
  paper: "a4",
  margin: (x: 2cm, top: 2cm, bottom: 2.6cm),
  footer: align(center, text(size: 8pt, fill: muted, d.footer)),
)
#set text(font: "Inter", size: 10pt, lang: "fr")

// En-tête : praticien à gauche, titre et numéro à droite.
#grid(
  columns: (1fr, auto),
  gutter: 1.5em,
  [
    #text(weight: "bold", size: 13pt, d.issuer.name) \
    #d.issuer.title \
    #if d.issuer.office_name != "" [#d.issuer.office_name \ ]
    #for line in d.issuer.address_lines [#line \ ]
    #if d.issuer.phone != "" [Tél. #d.issuer.phone \ ]
    #if d.issuer.email != "" [#d.issuer.email \ ]
    #v(0.3em)
    #text(size: 9pt, fill: muted)[
      #d.issuer.professional_id_label #d.issuer.professional_id · SIRET #d.issuer.siret
    ]
  ],
  align(right)[
    #text(weight: "bold", size: 18pt, d.title) \
    N° #d.number \
    #text(fill: muted, d.date)
  ],
)

#v(1cm)

// Destinataire.
#align(right, block(fill: luma(244), inset: 12pt, radius: 4pt, width: 7.5cm, align(left)[
  #text(size: 8pt, fill: muted, tracking: 0.05em, upper("Patient")) \
  #text(weight: "semibold", d.patient.name) \
  #for line in d.patient.address_lines [#line \ ]
]))

#v(1cm)

#if d.cancels != none [
  Le présent avoir annule la facture n° #d.cancels.
  #v(0.4em)
]

#table(
  columns: (1fr, auto),
  stroke: none,
  inset: (x: 0pt, y: 9pt),
  table.hline(stroke: 1pt),
  [*Désignation*], align(right)[*Montant*],
  table.hline(stroke: 0.5pt + luma(200)),
  [#d.label · séance du #d.service_date], align(right, d.amount),
  table.hline(stroke: 0.5pt + luma(200)),
  [*Total*], align(right, text(weight: "bold", size: 12pt, d.amount)),
)

#v(0.5cm)
#d.payment

#v(1fr)
#align(right)[Fait à #d.issuer.city, le #d.date]
