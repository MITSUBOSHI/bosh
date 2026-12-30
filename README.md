# bosh

個人のターミナルで使う、Rust製のシェルです。
POSIX.1-2024との互換性を必須目標とし、`[[ ... ]]`と配列にはzshの既定動作を採用します。
環境変数の出所と、direnvが読み込んだ設定ファイルを確認できます。

現在は開発版です。
基本操作は動きますが、POSIX全体とzsh拡張全体の互換性は未達です。
既定シェルへの切り替え前に、[実装状況](docs/implementation-status.md)を確認してください。

## ビルドと起動

現在の対象はLinux、入力と環境変数はUTF-8です。
Rust 1.101.0を`rust-toolchain.toml`で固定しています。
この版は2026-12-30時点で確認した[最新安定版](https://blog.rust-lang.org/2026/12/24/Rust-1.101.0/)です。

```sh
cargo build --release --locked
./target/release/bosh
./target/release/bosh -c 'files=(one "two three"); printf "%s\n" "${files[2]}"'
./target/release/bosh -c '[[ "notes.txt" == *.txt ]] && echo matched'
```

外部コマンドはbosh自身の評価器から起動します。
他のシェルへの一括委譲は行っていません。
`-c`、スクリプトファイル、標準入力からも実行できます。

## 環境変数の確認

```sh
export EDITOR=vim
bosh-env explain EDITOR
bosh-env history EDITOR
bosh-env list
```

説明画面は値を伏せ、設定元と公開状態を表示します。
履歴に記録するのは変数名と変更元で、以前の値は保存しません。
標準の`set`や`export -p`は値を表示するため、秘密を伏せる用途には使わないでください。

## direnvとの連携

現在は明示的に同期する方式です。
既存のdirenvの許可状態を使い、boshが自動で許可することはありません。

```sh
cd ~/projects/myapp
bosh-env sync-direnv
bosh-env files
bosh-env explain DATABASE_URL
bosh-env show-file 2
bosh-env edit-file 2
```

ファイルIDは`files`の出力で確認します。
`show-file`は内容を表示する明示操作なので、ファイル中の秘密値も表示されます。
`edit-file`は`VISUAL`、`EDITOR`、`vi`の順に選んだ実行ファイルを起動します。
現在はこれらの変数を単一の実行ファイル名として扱い、追加引数やシェル構文は解釈しません。
編集後の許可と再同期は通常のdirenv操作で行います。

`.env`などの入れ子のファイルも記録する場合、許可対象の`.envrc`から次のヘルパーを明示的に読み込みます。
パスは配置先に合わせて変更してください。

```bash
source /absolute/path/to/bosh/integration/direnv.bash
bosh_dotenv .env
# 追加の設定ファイルには bosh_source_env ./other.envrc を使う
```

既存の`dotenv`を自動で置き換える機能ではありません。
ヘルパーを使わない場合、環境差分と主な`.envrc`は確認できますが、入れ子の読み込み経路は取得できません。
ファイルの読み込み記録から、個々の変数の設定行を推測しません。

## 検証

比較テストにはzsh、direnv、Python 3、標準的なUnixユーティリティが必要です。
ユーザーの設定を使わず、一時ディレクトリと制御した環境で実行します。

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
python3 scripts/test_pty.py
```

入力編集、補完、メモリ内の履歴はrustylineを利用します。
コマンド履歴はディスクに自動保存しません。
先頭に空白を付けた入力は、メモリ内の履歴にも追加しません。

設計と計画は[docs](docs/README.md)、防御策と制限は[セキュリティ方針](docs/security.md)を参照してください。
