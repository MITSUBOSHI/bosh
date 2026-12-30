# bosh ドキュメント

bosh は、個人のターミナルで常用し、作業環境がどこで設定されたかを確認・管理できるPOSIX 互換の自作シェルを目指す。

2026-12-30 時点の設計案と実装計画。Rust 1.101.0で開発版を実装済み。要件全体は未達。ユーザーが求めた要件と、実現するための提案を区別して記載する。

動作確認と制限は[実装状況](implementation-status.md)、起動方法は[プロジェクトREADME](../README.md)を参照。

## 読む順序

1. [設計書](design.md)：目的、シェルの役割、必要な機能、構成、未決定事項。
2. [環境変数・direnv 連携](environment.md)：設定元、変更履歴、関連ファイルの確認と管理。
3. [実装計画](tasks/plan.md)：依存関係、作業単位、受け入れ条件と検証方法。
4. [進捗チェックリスト](tasks/todo.md)：実装の進捗管理。
5. [設計判断案](decisions/0001-environment-provenance.md)：環境変数の追跡を中核に置く理由。

6. [POSIX 互換方針](posix.md)：基準、対応範囲、拡張との境界、検証条件。
7. [POSIX 互換の設計判断](decisions/0002-posix-compatibility.md)：必須要件と実装方針。

8. [セキュリティ方針](security.md)：信頼境界、防御策、依存の照会結果。
9. [Rustとzsh拡張の判断](decisions/0003-rust-zsh-security.md)：追加された必須要件。

設計書には未実装の提案も含む。現在利用できる機能は実装状況で確認する。
