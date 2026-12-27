// SPDX-License-Identifier: AGPL-3.0-only
pub mod archive_service;
pub mod audit;
pub mod backup;
pub mod dataset_service;
pub mod migrations;
pub mod models;
pub mod unit_service;
pub mod variable_service;
pub mod import_service;
pub mod validation_service;
pub mod indicator_service;
pub mod label_service;
pub mod portal_service;
pub mod mapping_service;
pub mod sdi_service;
pub mod export_service;
pub mod wilayah_seed;
pub mod indeks_desa;
pub mod institution_service;
pub mod dataset_period_service;
pub mod dashboard_service;
pub mod quality_service;
pub mod correction_service;
pub mod metadata_service;
pub mod package_service;
pub mod readiness_service;
pub mod ref_list_service;
pub mod ref_list_edit_service;
pub mod region_reference;
pub mod entry_service;
pub mod record_column_service;
pub mod record_service;
pub mod record_quality;
pub mod recap_service;
pub mod personal_service;
pub mod history_service;
pub mod form_import_service;
#[cfg(test)]
mod dataset_umum_tests;
#[cfg(test)]
mod daftar_acuan_tests;
#[cfg(test)]
mod indikator_lintas_tests;
#[cfg(test)]
mod baris_bebas_tests;
#[cfg(test)]
mod data_pribadi_tests;
#[cfg(test)]
mod riwayat_tests;
#[cfg(test)]
mod impor_isian_tests;
#[cfg(test)]
mod arsip_tests;
