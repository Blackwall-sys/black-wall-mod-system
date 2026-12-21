//! Recursos .app ligados aos penteados do jogo 2.5.0 e da Steam 2.51.

include!("slots_cabelo_25.rs");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corpo {
    Feminino,
    Masculino,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlvoDeCabelo {
    pub corpo: Corpo,
    /// Posição no seletor, com base zero.
    pub indice: usize,
    pub primeira_pessoa: bool,
    pub terceira_pessoa: bool,
}

/// Hashes .app do slot, na ordem terceira e primeira pessoa. O slot sem cabelo não tem .app.
pub fn recursos_do_slot(corpo: Corpo, indice: usize) -> Option<(u64, u64)> {
    let lista = match corpo {
        Corpo::Feminino => FEMININO.as_slice(),
        Corpo::Masculino => MASCULINO.as_slice(),
    };
    lista
        .get(indice)
        .copied()
        .filter(|&(tpp, fpp)| tpp != 0 && fpp != 0)
}

/// Reconhece referências diretas aos .app do seletor de penteados no índice de um archive.
pub fn detectar(contem_recurso: impl Fn(u64) -> bool) -> impl Iterator<Item = AlvoDeCabelo> {
    [
        (Corpo::Feminino, FEMININO.as_slice()),
        (Corpo::Masculino, MASCULINO.as_slice()),
    ]
    .into_iter()
    .flat_map(|(corpo, slots)| {
        slots
            .iter()
            .enumerate()
            .map(move |(indice, &(tpp, fpp))| (corpo, indice, tpp, fpp))
    })
    .filter_map(move |(corpo, indice, tpp, fpp)| {
        let terceira_pessoa = tpp != 0 && contem_recurso(tpp);
        let primeira_pessoa = fpp != 0 && contem_recurso(fpp);
        (primeira_pessoa || terceira_pessoa).then_some(AlvoDeCabelo {
            corpo,
            indice,
            primeira_pessoa,
            terceira_pessoa,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource_path_hash;

    #[test]
    fn indice_do_penteado_nao_depende_do_numero_no_nome_do_recurso() {
        let tpp = resource_path_hash(
            "base/characters/head/player_base_heads/appearances/hairs/hh_009_pwa__hairs_079.app",
        );
        let fpp = resource_path_hash("base/characters/head/player_base_heads/appearances/hairs/fpp/hh_009_pma__hairs_085_fpp.app");
        let olhos = resource_path_hash(
            "base/characters/head/player_base_heads/appearances/head/he_000__basehead.app",
        );
        let achados: Vec<_> = detectar(|hash| [tpp, fpp, olhos, 0].contains(&hash)).collect();

        assert_eq!(
            achados,
            [
                AlvoDeCabelo {
                    corpo: Corpo::Feminino,
                    indice: 9,
                    primeira_pessoa: false,
                    terceira_pessoa: true
                },
                AlvoDeCabelo {
                    corpo: Corpo::Masculino,
                    indice: 9,
                    primeira_pessoa: true,
                    terceira_pessoa: false
                },
            ]
        );
    }
}
