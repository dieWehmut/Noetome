use std::env;
use std::io::{self, Write};
use std::process::ExitCode;

use noetome_cli::{
    CliCommand, audit_store, bench_store, change_store, diagnostics_store, extraction,
    extraction_api, extraction_verify, fixture, fixture_compile, index_store, journal_store,
    migrate_store, outline_store, pdf_parse, plan_store, project, relevance_store, research_store,
    retention_store, retrieval_store, revision_store, scale_store, soak_store, source,
    structure_store, template_store, vault_store, vault_update,
};

fn main() -> ExitCode {
    // Keep OS-native arguments: malformed Unicode is an input error, not a panic.
    let args: Vec<_> = env::args_os().skip(1).collect();
    let command = match noetome_cli::parse(&args) {
        Ok(command) => command,
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "{error}");
            return ExitCode::from(2);
        }
    };

    let mut result_code = 0;
    let output = match command {
        CliCommand::Draft(args) => match noetome_cli::study_draft::execute(&args) {
            Ok(output) => output,
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "DRAFT: {error}");
                return ExitCode::from(3);
            }
        },
        CliCommand::Compile(command) => {
            let running = matches!(
                &command,
                noetome_cli::production_compile::command::Command::Run(..)
            );
            match noetome_cli::production_compile::command::execute(command) {
                Ok(output) => {
                    if running {
                        let value: serde_json::Value =
                            serde_json::from_str(&output).expect("compile result serializes");
                        if value["status"] == "failed" || value["status"] == "budget_stop" {
                            result_code = 3;
                        }
                    }
                    output
                }
                Err(error) => {
                    let _ = writeln!(io::stderr().lock(), "{error}");
                    return ExitCode::from(error.exit_code());
                }
            }
        }
        CliCommand::Corpus(command) => {
            let read_only = matches!(
                &command,
                noetome_cli::corpus::command::Command::Status(..)
                    | noetome_cli::corpus::command::Command::List(..)
                    | noetome_cli::corpus::command::Command::Pages(..)
                    | noetome_cli::corpus::command::Command::Help
            );
            match noetome_cli::corpus::command::execute(command) {
                Ok(value) => {
                    if !read_only
                        && (value["status"] == "failed" || value["status"] == "password_required")
                    {
                        result_code = 3;
                    }
                    serde_json::to_string_pretty(&value).expect("JSON value serializes") + "\n"
                }
                Err(error) => {
                    let _ = writeln!(io::stderr().lock(), "{error}");
                    return ExitCode::from(error.exit_code());
                }
            }
        }
        CliCommand::RunHelp => noetome_cli::RUN_HELP.to_owned(),
        CliCommand::ApiRunInit { config, budget } => api_run_result(
            noetome_cli::request_run::init(&config, &budget),
            &mut result_code,
        ),
        CliCommand::ApiRunStart {
            config,
            budget,
            output,
            paused,
        } => api_run_result(
            noetome_cli::request_run::start(&config, &budget, &output, paused),
            &mut result_code,
        ),
        CliCommand::ApiRunResume {
            config,
            budget,
            output,
        } => api_run_result(
            noetome_cli::request_run::resume(&config, &budget, &output),
            &mut result_code,
        ),
        CliCommand::ApiRunStatus { budget, output } => api_run_result(
            noetome_cli::request_run::status(&budget, &output),
            &mut result_code,
        ),
        CliCommand::RunStart {
            case,
            output,
            paused,
        } => match noetome_cli::fixture_run::start(&case, &output, paused) {
            Ok(output) => {
                if output.failed {
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::RunResume { case, output } => {
            match noetome_cli::fixture_run::resume(&case, &output) {
                Ok(output) => {
                    if output.failed {
                        result_code = 3;
                    }
                    output.json
                }
                Err(error) => {
                    let _ = writeln!(io::stderr().lock(), "{error}");
                    return ExitCode::from(error.exit_code());
                }
            }
        }
        CliCommand::RunStatus(root) => match noetome_cli::fixture_run::status(&root) {
            Ok(output) => {
                if output.failed {
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::RunPause(root) => match noetome_cli::fixture_run::control(&root, "pause") {
            Ok(output) => {
                if output.failed {
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::RunCancel(root) => match noetome_cli::fixture_run::control(&root, "cancel") {
            Ok(output) => {
                if output.failed {
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::KnowledgeHelp => noetome_cli::KNOWLEDGE_HELP.to_owned(),
        CliCommand::ScanFormula {
            case,
            api_config,
            profile,
            output,
        } => match noetome_cli::scan_formula::run(&case, &api_config, &profile, &output) {
            Ok(output) => {
                if output.failed {
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::Image {
            case,
            profile,
            output,
        } => match noetome_cli::image_fidelity::run(&case, &profile, &output) {
            Ok(output) => {
                if output.failed {
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::Formula {
            case,
            profile,
            output,
        } => match noetome_cli::formula::run(&case, &profile, &output) {
            Ok(output) => {
                if output.failed {
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::ProcessReview {
            project,
            case,
            output,
        } => match noetome_cli::process_review::run(&project, &case, &output) {
            Ok(output) => {
                if output.failed {
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::ProcessFlow {
            project,
            case,
            reviewed,
            profile,
            output,
        } => match noetome_cli::process_flow::run(&project, &case, &reviewed, &profile, &output) {
            Ok(output) => {
                if output.failed {
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::KnowledgePresent {
            project,
            case,
            coordinated,
            output,
        } => match noetome_cli::knowledge_presentation::run(&project, &case, &coordinated, &output)
        {
            Ok(output) => {
                if output.failed {
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::KnowledgeCoordinate {
            project,
            case,
            output,
        } => match noetome_cli::knowledge_coordinate::run(&project, &case, &output) {
            Ok(output) => {
                if output.failed {
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::Help => noetome_cli::HELP.to_owned(),
        CliCommand::ProjectHelp => noetome_cli::PROJECT_HELP.to_owned(),
        CliCommand::SourceHelp => noetome_cli::SOURCE_HELP.to_owned(),
        CliCommand::PreviewHelp => noetome_cli::PREVIEW_HELP.to_owned(),
        CliCommand::PreviewChoices { project, import_id } => preview_result(
            noetome_cli::extraction_preview::choices(&project, &import_id),
            &mut result_code,
        ),
        CliCommand::PreviewUnits {
            project,
            import_id,
            selection,
        } => preview_result(
            noetome_cli::extraction_preview::selected_units_from_file(
                &project, &import_id, &selection,
            ),
            &mut result_code,
        ),
        CliCommand::PreviewExport {
            project,
            import_id,
            api_root,
            output,
        } => preview_result(
            noetome_cli::extraction_preview::export(&project, &import_id, &api_root, &output),
            &mut result_code,
        ),
        CliCommand::ExtractionHelp => noetome_cli::EXTRACTION_HELP.to_owned(),
        CliCommand::ExtractVerify {
            project,
            import_id,
            case,
            output,
        } => match extraction_verify::run(&project, &import_id, &case, &output) {
            Ok(output) => {
                if output.failed {
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::ExtractApi {
            project,
            import_id,
            config,
            output,
            cancel_file,
        } => match extraction_api::run(
            &project,
            &import_id,
            &config,
            &output,
            cancel_file.as_deref(),
        ) {
            Ok(output) => {
                if let Some((code, message)) = output.failure {
                    let _ = writeln!(io::stderr().lock(), "{code}：{message}");
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::ExtractFake {
            project,
            import_id,
            case,
            output,
            cancel_file,
        } => match extraction::fake(&project, &import_id, &case, &output, cancel_file.as_deref()) {
            Ok(output) => {
                if let Some((code, message)) = output.failure {
                    let _ = writeln!(io::stderr().lock(), "{code}：{message}");
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::CaseHelp => noetome_cli::CASE_HELP.to_owned(),
        CliCommand::CaseCompile { case, output } => {
            match fixture_compile::compile(&case, &output) {
                Ok(result) => {
                    if result.failed {
                        let _ = writeln!(
                            io::stderr().lock(),
                            "CASE_COMPILATION_FAILED：fixture编译未完成，请查看JSON问题及保留的阶段现场。已有目标不自动接管。"
                        );
                        result_code = 3;
                    }
                    result.json
                }
                Err(error) => {
                    let _ = writeln!(io::stderr().lock(), "{error}");
                    return ExitCode::from(error.exit_code());
                }
            }
        }
        CliCommand::CaseVerify(path) => match fixture::verify(&path) {
            Ok(output) => {
                if output.failed {
                    let _ = writeln!(
                        io::stderr().lock(),
                        "CASE_VERIFICATION_FAILED：fixture契约校验未通过，请查看JSON中的规则和对象；没有发布产物。"
                    );
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::SourceParsePdf { file, output } => match pdf_parse::parse(&file, &output) {
            Ok(output) => {
                if let Some((code, message)) = output.failure {
                    let _ = writeln!(io::stderr().lock(), "{code}: {message}");
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                result_code = 3;
                pdf_parse::failure_json(&error)
            }
        },
        CliCommand::SourceInspectPdf(path) => match pdf_parse::inspect(&path) {
            Ok(output) => {
                if let Some((code, message)) = output.failure {
                    let _ = writeln!(io::stderr().lock(), "{code}: {message}");
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                result_code = 3;
                pdf_parse::failure_json(&error)
            }
        },
        CliCommand::Version => format!("noetome {}\n", noetome_cli::VERSION),
        CliCommand::ProjectInit(path) => match project::initialize(&path) {
            Ok(info) => project_summary("空项目初始化完成", &path, &info),
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::ProjectInspect(path) => match project::inspect(&path) {
            Ok(info) => project_summary("项目检查通过（只读）", &path, &info),
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::SourceImport {
            project,
            file,
            source_id,
        } => match source::import(&project, &file, source_id.as_deref()) {
            Ok(output) => {
                if let Some((code, message)) = output.failure {
                    let _ = writeln!(io::stderr().lock(), "{code}：{message}");
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::SourceImportFresh {
            project,
            file,
            source_id,
        } => match source::import_with_options(&project, &file, source_id.as_deref(), true) {
            Ok(output) => {
                if let Some((code, message)) = output.failure {
                    let _ = writeln!(io::stderr().lock(), "{code}：{message}");
                    result_code = 3;
                }
                output.json
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::from(error.exit_code());
            }
        },
        CliCommand::SourceInspect { project, import_id } => {
            match source::inspect_output(&project, &import_id) {
                Ok(output) => {
                    if let Some((code, message)) = output.failure {
                        let _ = writeln!(io::stderr().lock(), "{code}：{message}");
                        result_code = 3;
                    }
                    output.json
                }
                Err(error) => {
                    let _ = writeln!(io::stderr().lock(), "{error}");
                    return ExitCode::from(error.exit_code());
                }
            }
        }
        CliCommand::VaultHelp => noetome_cli::VAULT_HELP.to_owned(),
        CliCommand::VaultAdopt { author, root } => {
            vault_result(vault_store::adopt(&author, &root), &mut result_code)
        }
        CliCommand::VaultPlan {
            root,
            candidate,
            plan,
        } => vault_result(
            vault_update::plan(&root, &candidate, &plan),
            &mut result_code,
        ),
        CliCommand::VaultReview { root, plan, output } => vault_result(
            vault_update::review(&root, &plan, &output),
            &mut result_code,
        ),
        CliCommand::VaultApproveReviewed {
            root,
            plan,
            decisions,
            approval,
        } => vault_result(
            vault_update::approve_reviewed(&root, &plan, &decisions, &approval),
            &mut result_code,
        ),
        CliCommand::VaultApprove {
            root,
            plan,
            approval,
        } => vault_result(
            vault_update::approve(&root, &plan, &approval),
            &mut result_code,
        ),
        CliCommand::VaultPublish { root, approval } => {
            vault_result(vault_update::publish(&root, &approval), &mut result_code)
        }
        CliCommand::VaultStatus { root } => {
            vault_result(vault_store::status(&root), &mut result_code)
        }
        CliCommand::VaultRollback { root, plan } => {
            vault_result(vault_update::rollback(&root, &plan), &mut result_code)
        }
        CliCommand::ResearchHelp => noetome_cli::RESEARCH_HELP.to_owned(),
        CliCommand::ResearchAdopt { author, root } => {
            vault_result(research_store::adopt(&author, &root), &mut result_code)
        }
        CliCommand::ResearchObserve { root, file } => {
            vault_result(research_store::observe(&root, &file), &mut result_code)
        }
        CliCommand::ResearchDecide { root, file } => {
            vault_result(research_store::decide(&root, &file), &mut result_code)
        }
        CliCommand::ResearchList { root } => {
            vault_result(research_store::list(&root), &mut result_code)
        }
        CliCommand::ResearchStatus { root } => {
            vault_result(research_store::status(&root), &mut result_code)
        }
        CliCommand::RetrieveHelp => noetome_cli::RETRIEVAL_HELP.to_owned(),
        CliCommand::RetrieveAdopt { plan, root } => {
            vault_result(retrieval_store::adopt(&plan, &root), &mut result_code)
        }
        CliCommand::RetrieveStep { root } => {
            vault_result(retrieval_store::step_text(&root), &mut result_code)
        }
        CliCommand::RetrieveRun { root } => {
            vault_result(retrieval_store::run(&root), &mut result_code)
        }
        CliCommand::RetrievePause { root } => {
            vault_result(retrieval_store::pause(&root), &mut result_code)
        }
        CliCommand::RetrieveResume { root } => {
            vault_result(retrieval_store::resume(&root), &mut result_code)
        }
        CliCommand::RetrieveFinish { root, reason } => {
            vault_result(retrieval_store::finish(&root, &reason), &mut result_code)
        }
        CliCommand::RetrieveList { root } => {
            vault_result(retrieval_store::list(&root), &mut result_code)
        }
        CliCommand::RetrieveStatus { root } => {
            vault_result(retrieval_store::status(&root), &mut result_code)
        }
        CliCommand::RevisionHelp => noetome_cli::REVISION_HELP.to_owned(),
        CliCommand::RevisionAdopt { author, root } => {
            vault_result(revision_store::adopt(&author, &root), &mut result_code)
        }
        CliCommand::RevisionGap { root, file } => {
            vault_result(revision_store::gap(&root, &file), &mut result_code)
        }
        CliCommand::RevisionRevise { root, file } => {
            vault_result(revision_store::revise(&root, &file), &mut result_code)
        }
        CliCommand::RevisionList { root } => {
            vault_result(revision_store::list(&root), &mut result_code)
        }
        CliCommand::RevisionStatus { root } => {
            vault_result(revision_store::status(&root), &mut result_code)
        }
        CliCommand::OutlineHelp => noetome_cli::OUTLINE_HELP.to_owned(),
        CliCommand::OutlineAdopt { author, root } => {
            vault_result(outline_store::adopt(&author, &root), &mut result_code)
        }
        CliCommand::OutlineBuild { root, output } => {
            vault_result(outline_store::build(&root, &output), &mut result_code)
        }
        CliCommand::OutlineList { root } => {
            vault_result(outline_store::list(&root), &mut result_code)
        }
        CliCommand::OutlineStatus { root } => {
            vault_result(outline_store::status(&root), &mut result_code)
        }
        CliCommand::RelevanceHelp => noetome_cli::RELEVANCE_HELP.to_owned(),
        CliCommand::RelevanceAdopt { author, root } => {
            vault_result(relevance_store::adopt(&author, &root), &mut result_code)
        }
        CliCommand::RelevanceBuild { root, output } => {
            vault_result(relevance_store::build(&root, &output), &mut result_code)
        }
        CliCommand::RelevanceList { root } => {
            vault_result(relevance_store::list(&root), &mut result_code)
        }
        CliCommand::RelevanceStatus { root } => {
            vault_result(relevance_store::status(&root), &mut result_code)
        }
        CliCommand::StructureHelp => noetome_cli::STRUCTURE_HELP.to_owned(),
        CliCommand::StructureAdopt { family, root } => {
            vault_result(structure_store::adopt(&family, &root), &mut result_code)
        }
        CliCommand::StructureBuild { root, output } => {
            vault_result(structure_store::build(&root, &output), &mut result_code)
        }
        CliCommand::StructureList { root } => {
            vault_result(structure_store::list(&root), &mut result_code)
        }
        CliCommand::StructureStatus { root } => {
            vault_result(structure_store::status(&root), &mut result_code)
        }
        CliCommand::MigrateHelp => noetome_cli::MIGRATE_HELP.to_owned(),
        CliCommand::MigrateAdopt { plan, root } => {
            vault_result(migrate_store::adopt(&plan, &root), &mut result_code)
        }
        CliCommand::MigrateBuild { root, output } => {
            vault_result(migrate_store::build(&root, &output), &mut result_code)
        }
        CliCommand::MigrateList { root } => {
            vault_result(migrate_store::list(&root), &mut result_code)
        }
        CliCommand::MigrateStatus { root } => {
            vault_result(migrate_store::status(&root), &mut result_code)
        }
        CliCommand::IndexHelp => noetome_cli::INDEX_HELP.to_owned(),
        CliCommand::IndexAdopt { project, root } => {
            vault_result(index_store::adopt(&project, &root), &mut result_code)
        }
        CliCommand::IndexBuild { root, output } => {
            vault_result(index_store::build(&root, &output), &mut result_code)
        }
        CliCommand::IndexRelocate { root, directory } => {
            vault_result(index_store::relocate(&root, &directory), &mut result_code)
        }
        CliCommand::IndexList { root } => vault_result(index_store::list(&root), &mut result_code),
        CliCommand::IndexStatus { root } => {
            vault_result(index_store::status(&root), &mut result_code)
        }
        CliCommand::AuditHelp => noetome_cli::AUDIT_HELP.to_owned(),
        CliCommand::AuditAdopt { project, root } => {
            vault_result(audit_store::adopt(&project, &root), &mut result_code)
        }
        CliCommand::AuditBuild { root, output } => {
            vault_result(audit_store::build(&root, &output), &mut result_code)
        }
        CliCommand::AuditList { root } => vault_result(audit_store::list(&root), &mut result_code),
        CliCommand::AuditStatus { root } => {
            vault_result(audit_store::status(&root), &mut result_code)
        }
        CliCommand::PlanHelp => noetome_cli::PLAN_HELP.to_owned(),
        CliCommand::PlanAdopt { project, root } => {
            vault_result(plan_store::adopt(&project, &root), &mut result_code)
        }
        CliCommand::PlanBuild { root, output } => {
            vault_result(plan_store::build(&root, &output), &mut result_code)
        }
        CliCommand::PlanList { root } => vault_result(plan_store::list(&root), &mut result_code),
        CliCommand::PlanStatus { root } => {
            vault_result(plan_store::status(&root), &mut result_code)
        }
        CliCommand::TemplateHelp => noetome_cli::TEMPLATE_HELP.to_owned(),
        CliCommand::TemplateAdopt { project, root } => {
            vault_result(template_store::adopt(&project, &root), &mut result_code)
        }
        CliCommand::TemplateBuild { root, output } => {
            vault_result(template_store::build(&root, &output), &mut result_code)
        }
        CliCommand::TemplateList { root } => {
            vault_result(template_store::list(&root), &mut result_code)
        }
        CliCommand::TemplateStatus { root } => {
            vault_result(template_store::status(&root), &mut result_code)
        }
        CliCommand::ScaleHelp => noetome_cli::SCALE_HELP.to_owned(),
        CliCommand::BenchHelp => noetome_cli::BENCH_HELP.to_owned(),
        CliCommand::BenchMeasure {
            notes,
            edits,
            samples,
            warmup,
            output,
        } => vault_result(
            bench_store::measure(&notes, &edits, &samples, &warmup, &output),
            &mut result_code,
        ),
        CliCommand::SoakHelp => noetome_cli::SOAK_HELP.to_owned(),
        CliCommand::SoakRun {
            rounds,
            interval_ms,
            pause_after_ms,
            max_rss_growth_bytes,
            output,
        } => vault_result(
            soak_store::run(
                &rounds,
                &interval_ms,
                pause_after_ms.as_deref(),
                &max_rss_growth_bytes,
                &output,
            ),
            &mut result_code,
        ),
        CliCommand::ScaleMeasure {
            pages,
            headings,
            paragraphs,
            output,
        } => vault_result(
            scale_store::measure(&pages, &headings, &paragraphs, &output),
            &mut result_code,
        ),
        CliCommand::ChangeHelp => noetome_cli::CHANGE_HELP.to_owned(),
        CliCommand::ChangeAdopt { project, root } => {
            vault_result(change_store::adopt(&project, &root), &mut result_code)
        }
        CliCommand::ChangeBuild { root, output } => {
            vault_result(change_store::build(&root, &output), &mut result_code)
        }
        CliCommand::ChangeList { root } => {
            vault_result(change_store::list(&root), &mut result_code)
        }
        CliCommand::ChangeStatus { root } => {
            vault_result(change_store::status(&root), &mut result_code)
        }
        CliCommand::JournalHelp => noetome_cli::JOURNAL_HELP.to_owned(),
        CliCommand::JournalAdopt { project, root } => {
            vault_result(journal_store::adopt(&project, &root), &mut result_code)
        }
        CliCommand::JournalBuild { root, output } => {
            vault_result(journal_store::build(&root, &output), &mut result_code)
        }
        CliCommand::JournalList { root } => {
            vault_result(journal_store::list(&root), &mut result_code)
        }
        CliCommand::JournalStatus { root } => {
            vault_result(journal_store::status(&root), &mut result_code)
        }
        CliCommand::DiagnosticsHelp => noetome_cli::DIAGNOSTICS_HELP.to_owned(),
        CliCommand::DiagnosticsAdopt { project, root } => {
            vault_result(diagnostics_store::adopt(&project, &root), &mut result_code)
        }
        CliCommand::DiagnosticsBuild { root, output } => {
            vault_result(diagnostics_store::build(&root, &output), &mut result_code)
        }
        CliCommand::DiagnosticsList { root } => {
            vault_result(diagnostics_store::list(&root), &mut result_code)
        }
        CliCommand::DiagnosticsStatus { root } => {
            vault_result(diagnostics_store::status(&root), &mut result_code)
        }
        CliCommand::RetentionHelp => noetome_cli::RETENTION_HELP.to_owned(),
        CliCommand::RetentionAdopt { project, root } => {
            vault_result(retention_store::adopt(&project, &root), &mut result_code)
        }
        CliCommand::RetentionBuild { root, output } => {
            vault_result(retention_store::build(&root, &output), &mut result_code)
        }
        CliCommand::RetentionList { root } => {
            vault_result(retention_store::list(&root), &mut result_code)
        }
        CliCommand::RetentionStatus { root } => {
            vault_result(retention_store::status(&root), &mut result_code)
        }
    };

    if io::stdout().lock().write_all(output.as_bytes()).is_err() {
        let _ = writeln!(io::stderr().lock(), "CLI_OUTPUT_ERROR：无法写入标准输出。");
        return ExitCode::from(1);
    }
    ExitCode::from(result_code)
}

fn api_run_result(
    result: Result<source::CommandOutput, project::ProjectError>,
    result_code: &mut u8,
) -> String {
    match result {
        Ok(output) => {
            if let Some((code, message)) = output.failure {
                let _ = writeln!(io::stderr().lock(), "{code}：{message}");
                *result_code = 3;
            }
            output.json
        }
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "{error}");
            // main retains the single common stdout/exit path.
            *result_code = error.exit_code();
            String::new()
        }
    }
}

fn vault_result(result: Result<String, project::ProjectError>, result_code: &mut u8) -> String {
    match result {
        Ok(text) => {
            if text.ends_with('\n') {
                text
            } else {
                format!("{text}\n")
            }
        }
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "{error}");
            *result_code = error.exit_code();
            String::new()
        }
    }
}

fn project_summary(result: &str, path: &std::path::Path, info: &project::ProjectInfo) -> String {
    let stage = if info.schema_version == 1 {
        "空项目，尚未登记来源"
    } else {
        "来源登记Schema；此状态只表示项目建立完成"
    };
    format!(
        "结果：{result}\n项目：{}\n项目 ID：{}\nSchema 版本：{}\n创建时间：{}\n状态：{}（{stage}）\n配置：{}\n数据库：{}\n单份UTF8文本通过source import登记；知识抽取和笔记生成尚未实现。\n",
        path.display(),
        info.project_id,
        info.schema_version,
        info.created_at,
        info.state,
        path.join("project.json").display(),
        path.join(&info.database).display(),
    )
}

fn preview_result(
    result: Result<serde_json::Value, project::ProjectError>,
    code: &mut u8,
) -> String {
    match result {
        Ok(value) => serde_json::to_string_pretty(&value).expect("JSON Value is serializable"),
        Err(error) => {
            *code = error.exit_code();
            let _ = writeln!(io::stderr().lock(), "{error}");
            String::new()
        }
    }
}
