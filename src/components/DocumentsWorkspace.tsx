import { useCallback, useEffect, useState } from "react";
import { ArrowRight, Check, FilePlus2, FileSpreadsheet, FileText, LoaderCircle, X } from "lucide-react";
import { useWorkbench } from "../store/workbench";
import { convertDocuments, describeError, pickDocumentPaths, pickFolder } from "../lib/api";
import { basename, humanDuration, isDocumentPath, isSheetPath, uid } from "../lib/format";
import { usePersistentState } from "../hooks/usePersistentState";
import type { JobOutcome } from "../lib/types";
import { ToolHeader } from "./ToolHeader";
import { DestinationPicker, LastOutcomeCard, PrivacyNote } from "./ui";

const DOCUMENT_FORMATS = [
  { id: "pdf", label: "PDF", note: "Paged, ready to share" },
  { id: "docx", label: "Word", note: "DOCX for Word or Pages" },
  { id: "odt", label: "ODT", note: "LibreOffice and Docs" },
  { id: "rtf", label: "RTF", note: "Opens almost anywhere" },
  { id: "html", label: "HTML", note: "A web page" },
  { id: "txt", label: "Text", note: "Words only, UTF-8" },
];

const SHEET_FORMATS = [
  { id: "xlsx", label: "Excel", note: "XLSX, every sheet kept" },
  { id: "csv", label: "CSV", note: "One file per sheet" },
  { id: "tsv", label: "TSV", note: "Tab-separated" },
  { id: "json", label: "JSON", note: "Rows for code and APIs" },
];

function FormatPicker({ options, value, onChange }: { options: typeof SHEET_FORMATS; value: string; onChange: (id: string) => void }) {
  return (
    <div className="format-picker">
      {options.map((option) => (
        <button key={option.id} className={`format-option ${value === option.id ? "is-active" : ""}`} onClick={() => onChange(option.id)}>
          <strong>{option.label}</strong>
          <span>{option.note}</span>
          {value === option.id && <Check size={12} />}
        </button>
      ))}
    </div>
  );
}

export function DocumentsWorkspace() {
  const { pushToast, recordActivity, activeJobs, startExternalJob, finishExternalJob, cancelActiveJob, pendingDrop, clearPendingDrop } = useWorkbench();
  const [files, setFiles] = useState<string[]>([]);
  const [documentFormat, setDocumentFormat] = usePersistentState("reformat.document-format.v1", "pdf");
  const [sheetFormat, setSheetFormat] = usePersistentState("reformat.sheet-format.v1", "xlsx");
  const [outputDir, setOutputDir] = usePersistentState<string | null>("reformat.documents-output.v1", null);
  const [jobId, setJobId] = useState<string | null>(null);
  const [outcome, setOutcome] = useState<JobOutcome | null>(null);
  const job = activeJobs.find((item) => item.id === jobId) ?? null;
  const documents = files.filter(isDocumentPath);
  const sheets = files.filter(isSheetPath);

  const addFiles = useCallback(
    (paths: string[]) => {
      const usable = paths.filter((path) => isDocumentPath(path) || isSheetPath(path));
      if (usable.length < paths.length) {
        pushToast({ kind: "info", title: `${paths.length - usable.length} ${paths.length - usable.length === 1 ? "file was" : "files were"} skipped`, detail: "Documents: DOCX, DOC, RTF, ODT, HTML, TXT. Spreadsheets: XLSX, XLS, ODS, CSV, TSV, JSON." });
      }
      setFiles((current) => [...current, ...usable.filter((path) => !current.includes(path))]);
      setOutcome(null);
    },
    [pushToast],
  );

  const chooseFiles = useCallback(async () => {
    try {
      addFiles(await pickDocumentPaths());
    } catch (reason) {
      pushToast({ kind: "error", title: "Couldn't open the file picker", detail: describeError(reason) });
    }
  }, [addFiles, pushToast]);

  useEffect(() => {
    if (!pendingDrop || pendingDrop.target !== "documents") return;
    clearPendingDrop();
    addFiles(pendingDrop.paths);
  }, [addFiles, clearPendingDrop, pendingDrop]);

  useEffect(() => {
    const onPick = (event: Event) => {
      if ((event as CustomEvent).detail === "documents") void chooseFiles();
    };
    window.addEventListener("reformat:pick", onPick);
    return () => window.removeEventListener("reformat:pick", onPick);
  }, [chooseFiles]);

  const convert = async () => {
    if (!files.length || job) return;
    const id = uid();
    setJobId(id);
    setOutcome(null);
    startExternalJob({ id, tool: "documents", title: "Converting documents", total: files.length, view: "documents" });
    try {
      const result = await convertDocuments({ jobId: id, inputs: files, outputDir, documentFormat, sheetFormat });
      setOutcome(result);
      const made = result.outputs.length;
      const failed = result.errors.length;
      recordActivity({
        tool: "documents",
        title: "Documents",
        detail: result.cancelled ? "Stopped early." : `${made} ${made === 1 ? "file" : "files"} in ${humanDuration(result.elapsedMs)}`,
        status: result.cancelled ? "cancelled" : failed && made ? "partial" : failed ? "failed" : "success",
        outputs: result.outputs,
        errors: result.errors,
      });
      if (result.cancelled) pushToast({ kind: "info", title: "Conversion stopped", detail: `${made} ${made === 1 ? "file was" : "files were"} finished first.` });
      else if (failed) pushToast({ kind: made ? "info" : "error", title: made ? `${failed} ${failed === 1 ? "file" : "files"} couldn't be converted` : "Nothing was converted", detail: result.errors[0]?.message });
      else pushToast({ kind: "success", title: made === 1 ? "Your file is ready" : `${made} files are ready`, revealPath: result.outputs[0]?.path });
      // Keep only what still needs attention: the files that failed, or were never reached.
      const done = new Set(result.outputs.map((output) => output.sourcePath));
      setFiles((current) => current.filter((path) => !done.has(path)));
    } catch (reason) {
      recordActivity({ tool: "documents", title: "Documents", detail: describeError(reason), status: "failed", outputs: [], errors: [] });
      pushToast({ kind: "error", title: "Couldn't convert these files", detail: describeError(reason) });
    } finally {
      finishExternalJob(id);
      setJobId(null);
    }
  };

  return (
    <div className="view-scroll fixed-page">
      <div className="page tool-page docs-page">
        <ToolHeader icon={FileText} title="Convert documents and spreadsheets" description="Word, RTF, web pages and text into PDF or Word; Excel, CSV and JSON into each other." accent="blue" />

        <div className="tool-layout">
          <div className="tool-primary">
            <div className="card source-card">
              <div className="card-head">
                <div>
                  <div className="card-title">Files to convert</div>
                  <div className="card-sub">Mix documents and spreadsheets; each kind uses its own format below.</div>
                </div>
                <div className="card-actions">
                  <button className="small-button" onClick={() => void chooseFiles()}><FilePlus2 size={13} /> Add files</button>
                </div>
              </div>
              {files.length === 0 ? (
                <div className="archive-empty">
                  <div className="archive-empty-art"><FileSpreadsheet size={26} /></div>
                  <strong>Add a document or spreadsheet</strong>
                  <span>DOCX, DOC, RTF, ODT, HTML, TXT · XLSX, XLS, ODS, CSV, TSV, JSON</span>
                  <div className="archive-empty-actions">
                    <button className="small-button" onClick={() => void chooseFiles()}>Choose files</button>
                  </div>
                </div>
              ) : (
                <div className="source-list">
                  {files.map((path) => (
                    <div className="source-row" key={path}>
                      <span className="source-icon">{isSheetPath(path) ? <FileSpreadsheet size={15} /> : <FileText size={15} />}</span>
                      <span className="source-name" title={path}>{basename(path)}</span>
                      <span className="source-path" title={path}>{path}</span>
                      <button className="icon-button" onClick={() => setFiles((current) => current.filter((item) => item !== path))} aria-label={`Remove ${basename(path)}`} disabled={Boolean(job)}><X size={14} /></button>
                    </div>
                  ))}
                </div>
              )}
              <div className="source-foot">
                <span>{documents.length} {documents.length === 1 ? "document" : "documents"} · {sheets.length} {sheets.length === 1 ? "spreadsheet" : "spreadsheets"}</span>
                <button className="text-button" onClick={() => setFiles([])} disabled={!files.length || Boolean(job)}>Clear all</button>
              </div>
            </div>

            <div className="card archive-format-card">
              <div className="card-head"><div><div className="card-title">Documents become</div><div className="card-sub">Text, headings, tables and pictures carry over. Complex Word layouts may shift.</div></div></div>
              <FormatPicker options={DOCUMENT_FORMATS} value={documentFormat} onChange={setDocumentFormat} />
              <div className="format-notes"><span>PDF pages are A4 or Letter, following your Mac's region.</span></div>
            </div>

            <div className="card archive-format-card">
              <div className="card-head"><div><div className="card-title">Spreadsheets become</div><div className="card-sub">Values are kept; formulas become their last result and formatting is dropped.</div></div></div>
              <FormatPicker options={SHEET_FORMATS} value={sheetFormat} onChange={setSheetFormat} />
              <div className="format-notes"><span>Numbers with leading zeros, like ZIP codes and IDs, stay text.</span><span>CSV input may use commas, semicolons or tabs.</span></div>
            </div>
          </div>

          <aside className="tool-aside">
            <div className="card inspector-card">
              <div className="inspector-head"><div><div className="eyebrow">OUTPUT</div><h2>New copies.</h2></div></div>
              <div className="inspector-body">
                <DestinationPicker
                  value={outputDir}
                  onChoose={async () => {
                    try {
                      const folder = await pickFolder("Choose where converted files go");
                      if (folder) setOutputDir(folder);
                    } catch (reason) {
                      pushToast({ kind: "error", title: "Couldn't choose that folder", detail: describeError(reason) });
                    }
                  }}
                  onReset={() => setOutputDir(null)}
                />
                <div className="archive-stat-list">
                  <div><span>Documents</span><strong>{documents.length ? `${documents.length} → ${DOCUMENT_FORMATS.find((item) => item.id === documentFormat)?.label}` : "—"}</strong></div>
                  <div><span>Spreadsheets</span><strong>{sheets.length ? `${sheets.length} → ${SHEET_FORMATS.find((item) => item.id === sheetFormat)?.label}` : "—"}</strong></div>
                </div>
                <PrivacyNote>Converted by macOS and Reformat on this Mac. Web pages never load outside images or links.</PrivacyNote>
              </div>
              <div className="inspector-foot">
                {job ? (
                  <div className="busy-footer">
                    <div className="busy-top"><span className="busy-label"><LoaderCircle size={14} className="spin" /> Converting</span><span className="busy-count">{job.completed} / {job.total}</span></div>
                    <div className="progress-track"><span style={{ width: `${Math.max(3, Math.round((job.completed / Math.max(1, job.total)) * 100))}%` }} /></div>
                    <div className="busy-bottom"><span>{job.status === "cancelling" ? "Stopping after this file…" : "Originals are never changed."}</span><button className="text-button danger" onClick={() => void cancelActiveJob(job.id)}>Cancel</button></div>
                  </div>
                ) : (
                  <button className="primary-button" disabled={!files.length} onClick={() => void convert()}>
                    <span>{files.length ? `Convert ${files.length} ${files.length === 1 ? "file" : "files"}` : "Add files to start"}</span>
                    <span className="primary-arrow"><ArrowRight size={16} /></span>
                  </button>
                )}
              </div>
            </div>
            {outcome && <LastOutcomeCard outcome={outcome} compact label="Last conversion" />}
          </aside>
        </div>
      </div>
    </div>
  );
}
