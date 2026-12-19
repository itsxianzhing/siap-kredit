/** Shared API response shapes (mirrors the Rust structs serialized by Axum). */

export interface HealthResponse {
  status: string;
  service: string;
  database: string;
  demo_mode: string;
  llm_configured: boolean;
}

export interface Applicant {
  id: string;
  name: string;
  phone: string | null;
  business_name: string | null;
  business_type: string | null;
  years_running: number | null;
  location: string | null;
  daily_revenue_min: number | null;
  daily_revenue_max: number | null;
  requested_amount: number | null;
  purpose: string | null;
  created_at: string;
}

export interface Message {
  id: string;
  applicant_id: string;
  role: string;
  content: string;
  image_url: string | null;
  created_at: string;
}

export interface DocumentStatus {
  type: string;
  label: string;
  provided: boolean;
}

export interface ScoreFactor {
  name: string;
  weight: number;
  points: number;
  max_points: number;
  reason: string;
}

export interface ScoreResult {
  score: number;
  category: string;
  factors: ScoreFactor[];
}

export interface Recommendation {
  requested_amount: number;
  recommended_limit: number;
  recommended_tenor_months: number;
  max_loan: number;
  installment_capacity: number;
  requested_installment: number;
  installment_ratio: number;
  risk_level: string;
  main_risks: string[];
  conditions: string[];
}

export interface Flag {
  severity: string;
  title: string;
  detail: string;
}

export interface MonthCashflow {
  month: string;
  label: string;
  revenue: number;
  expenses: number;
  net_profit: number;
  extrapolated: boolean;
}

export interface FinanceView {
  avg_monthly_revenue: number;
  avg_monthly_expenses: number;
  avg_monthly_net_profit: number;
  span_days: number;
  weeks_of_data: number;
  transaction_count: number;
  extrapolated: boolean;
  months: MonthCashflow[];
  installment_capacity: number;
  max_loan: number;
  recommended_limit: number;
  recommended_tenor_months: number;
  requested_amount: number;
  requested_installment: number;
  installment_ratio: number;
  seasonality_drop: number;
  seasonality_basis: string;
  high_flag_count: number;
  risk_level: string;
}

export interface FactorExplanation {
  factor: string;
  explanation: string;
}

export interface AnalysisView {
  executive_summary: string;
  strengths: string[];
  risks: string[];
  suggested_conditions: string[];
  factor_explanations: FactorExplanation[];
}

export interface MemoSection {
  key: string;
  title: string;
  content: string;
  original_content: string;
  edited: boolean;
}

export interface MemoDocument {
  sections: MemoSection[];
  generated_at: string;
  updated_at: string;
  disclaimer: string;
  source: string;
}

export interface ReadinessCard {
  score: number;
  category: string;
  bpr_category: string;
  avg_monthly_revenue: number;
  avg_monthly_expenses: number;
  avg_monthly_net_profit: number;
  installment_capacity: number;
  recommended_limit: number;
  recommended_tenor_months: number;
  requested_amount: number;
  requested_installment: number;
  weeks_of_data: number;
  documents: DocumentStatus[];
  steps: string[];
  factors: ScoreFactor[];
  summary: string;
  generated_at: string;
}

export interface Application {
  id: string;
  applicant_id: string;
  status: string;
  submitted_at: string | null;
  readiness: ReadinessCard | null;
  score: number | null;
  score_breakdown: unknown;
  flags: unknown;
  recommendation: unknown;
  memo: MemoDocument | null;
  analyst_note: string | null;
  decision_reason: string | null;
  decided_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface MonitoringMetrics {
  month_index: number;
  baseline_monthly_revenue: number;
  baseline_monthly_expenses: number;
  baseline_monthly_net_profit: number;
  recent_monthly_revenue: number;
  recent_monthly_expenses: number;
  recent_monthly_net_profit: number;
  drop_pct: number;
  period_days: number;
  warning: string;
}

export interface MonitoringSnapshot {
  id: string;
  applicant_id: string;
  month_index: number;
  metrics: MonitoringMetrics;
  warning: string;
  created_at: string;
}

export interface ApplicationDetail {
  application: Application;
  applicant: Applicant;
  finance: FinanceView;
  scoring: ScoreResult | null;
  flags: Flag[];
  documents: DocumentStatus[];
  recommendation: Recommendation | null;
  analysis: AnalysisView | null;
  monitoring: MonitoringSnapshot[];
}

export interface ApplicationListItem {
  id: string;
  applicant_id: string;
  name: string;
  business_name: string | null;
  business_type: string | null;
  location: string | null;
  requested_amount: number | null;
  status: string;
  score: number | null;
  category: string | null;
  flag_count: number;
  high_flag_count: number;
  submitted_at: string | null;
  created_at: string;
  updated_at: string;
  decided_at: string | null;
}

export interface ListResponse {
  applications: ApplicationListItem[];
}

export interface MessagesResponse {
  applicant: Applicant;
  application_id: string | null;
  status: string | null;
  messages: Message[];
  readiness_card: ReadinessCard | null;
  documents: DocumentStatus[];
}

export interface ChatRequest {
  applicant_id: string;
  message: string;
  image_base64?: string;
  image_mime?: string;
}

export interface ChatResponse {
  reply: string;
  readiness_card?: ReadinessCard;
}

export interface MemoSectionEdit {
  key: string;
  content: string;
}

export interface PatchMemoRequest {
  sections: MemoSectionEdit[];
  analyst_note?: string;
}

export interface PatchMemoResponse {
  memo: MemoDocument;
  analyst_note: string | null;
}

export interface MemoResponse {
  memo: MemoDocument;
}

export type Decision = 'approved' | 'rejected';

export interface DecisionRequest {
  decision: Decision;
  reason: string;
  analyst_note?: string;
}

export interface DecisionResponse {
  application: Application;
}

export interface SubmitResponse {
  application: Application;
}

export interface MonitoringResponse {
  snapshot: MonitoringSnapshot;
}

export interface SimpleResponse {
  status: string;
  message?: string;
}
