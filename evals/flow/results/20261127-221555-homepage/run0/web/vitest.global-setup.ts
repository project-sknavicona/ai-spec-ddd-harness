// テストは、ブラウザの時間帯が日本時間でない（UTC）状態で動かす（AC-0003-04・05）
export default function setup() {
  process.env.TZ = 'UTC'
}
