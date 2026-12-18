//! Cite window (toolbar, next to About): what to cite when APOST-3Dview is
//! used in published work, each entry as text and as BibTeX, and where the
//! papers of the individual methods are listed.

use egui::RichText;

use crate::app::App;

/// APOST-3D's list of the papers to cite for each analysis.
pub const METHOD_CITATIONS_URL: &str = "https://apost3d.readthedocs.io/en/latest/citations.html";

/// The program's repository, cited until its article is published.
const REPOSITORY_URL: &str = "https://github.com/mgimferrer/APOST3Dview";

/// The year of this version, for the software entry.
const SOFTWARE_YEAR: u32 = 2026;

/// One thing to cite.
pub struct Citation {
    /// What it is, as the window's heading names it.
    pub what: &'static str,
    /// The reference as it is printed.
    pub text: String,
    pub bibtex: String,
    /// Where it can be found: a DOI link or the repository.
    pub link: (String, String),
    /// A line under it, when one is needed.
    pub note: Option<&'static str>,
}

/// What to cite, in order: APOST-3Dview, then APOST-3D. APOST-3Dview's
/// own article is in review: until it is published, the program itself
/// (this version and its repository) is cited; then this entry becomes the
/// article.
pub fn citations() -> Vec<Citation> {
    let version = env!("CARGO_PKG_VERSION");
    vec![
        Citation {
            what: "APOST-3Dview",
            text: format!("M. Gimferrer, APOST-3Dview, version {version}, {SOFTWARE_YEAR}, {REPOSITORY_URL}"),
            bibtex: format!(
                "@misc{{apost3dview,\n  author = {{Gimferrer, Mart{{\\'i}}}},\n  title = {{{{APOST-3Dview}}, version {version}}},\n  year = {{{SOFTWARE_YEAR}}},\n  howpublished = {{\\url{{{REPOSITORY_URL}}}}}\n}}\n"
            ),
            link: (REPOSITORY_URL.to_string(), REPOSITORY_URL.to_string()),
            note: Some("The article describing APOST-3Dview is in review: once it is published, it is the reference to cite."),
        },
        Citation {
            what: "APOST-3D",
            text: "P. Salvador, E. Ramos-Cordoba, M. Montilla, L. Pujal and M. Gimferrer, APOST-3D: Chemical concepts from wavefunction analysis, J. Chem. Phys., 2024, 160, 172502".to_string(),
            // As doi2bib gives it (doi.org's BibTeX), one field per line,
            // with the article number Crossref leaves out.
            bibtex: "@article{Salvador_2024,\n  title = {APOST-3D: Chemical concepts from wavefunction analysis},\n  volume = {160},\n  ISSN = {1089-7690},\n  url = {http://dx.doi.org/10.1063/5.0206187},\n  DOI = {10.1063/5.0206187},\n  number = {17},\n  pages = {172502},\n  journal = {The Journal of Chemical Physics},\n  publisher = {AIP Publishing},\n  author = {Salvador, P. and Ramos-Cordoba, E. and Montilla, M. and Pujal, L. and Gimferrer, M.},\n  year = {2024},\n  month = may\n}\n".to_string(),
            link: ("DOI: 10.1063/5.0206187".to_string(), "https://doi.org/10.1063/5.0206187".to_string()),
            note: None,
        },
    ]
}

impl App {
    pub(crate) fn show_cite_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_cite;
        egui::Window::new("Cite APOST-3Dview")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.label("If you use APOST-3Dview in published work, please cite:");
                ui.add_space(6.0);
                let all = citations();
                for citation in &all {
                    ui.group(|ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(citation.what).strong());
                        ui.label(&citation.text);
                        ui.hyperlink_to(&citation.link.0, &citation.link.1);
                        if let Some(note) = citation.note {
                            ui.label(RichText::new(note).small().weak());
                        }
                        ui.horizontal(|ui| {
                            if ui.button("Copy citation").on_hover_text("The reference as text, to paste into a manuscript").clicked() {
                                ui.ctx().copy_text(citation.text.clone());
                                self.show_status(format!("The {} citation copied", citation.what));
                            }
                            if ui.button("Copy BibTeX").on_hover_text("The reference as a BibTeX entry, to paste into a .bib file").clicked() {
                                ui.ctx().copy_text(citation.bibtex.clone());
                                self.show_status(format!("The {} BibTeX entry copied", citation.what));
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
                if ui.button("Copy both as BibTeX").clicked() {
                    ui.ctx().copy_text(all.iter().map(|c| c.bibtex.as_str()).collect::<Vec<_>>().join("\n"));
                    self.show_status("Both BibTeX entries copied");
                }
                ui.add_space(8.0);
                ui.label(RichText::new("Please also cite the methods behind each analysis you used (the atomic definition, EOS, OSLO, IQA, local spin...): APOST-3D's documentation lists them, and its text report prints them at the top.").small());
                ui.hyperlink_to("Citations in APOST-3D's documentation", METHOD_CITATIONS_URL);
            });
        self.show_cite = open;
    }
}

#[cfg(test)]
mod tests {
    use super::citations;

    #[test]
    fn every_bibtex_entry_is_balanced_and_named() {
        for c in citations() {
            let opened = c.bibtex.matches('{').count();
            assert_eq!(opened, c.bibtex.matches('}').count(), "{}", c.bibtex);
            assert!(c.bibtex.starts_with('@') && c.bibtex.contains("title"), "{}", c.bibtex);
        }
        assert!(citations()[1].bibtex.contains("DOI = {10.1063/5.0206187}"));
        assert!(citations()[0].text.contains(env!("CARGO_PKG_VERSION")));
    }
}
