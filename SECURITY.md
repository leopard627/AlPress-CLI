# Handling terminal output

AlPress is a local review tool. Its filters do not redact secrets. If a filter declines an input, the raw data can reach the terminal or the calling agent. Use synthetic text for bug reports and demonstration logs.

- `detect` does not start programs. `run` and `raw` execute the program with your permissions. Inspect the command first.
- Filtered results have an unencrypted original under `~/.alpress-output-v1`. The directory is private to the OS user. A working-directory scope helps find the correct record. Anyone with access to that account may be able to read its files.
- Expiry is 24 hours from first storage. Cleanup is lazy. To remove the current working directory's records, run `alpress clear` there. `ALPRESS_NO_STORE=1` skips filtering and saving for new output. It does not erase older records.
- Avoid using a review view as input to scripts, patch tools or deployments. Review the original when making a decision that depends on omitted context.

## Private reports

Use GitHub's **Security → Report a vulnerability** if enabled. Otherwise use the [AlpRouter contact form](https://alprouter.com/en/business). Include the version, operating system and a minimal synthetic example. Do not post private information in public issues.

## 한국어 안내

이 도구는 비밀값을 가려 주지 않습니다. 원문이 그대로 터미널이나 코딩 도구에 전달될 수 있습니다. 압축한 원문은 내 컴퓨터에 평문으로 저장되고 만료 후 조회·목록 확인 시 정리됩니다. 즉시 삭제하려면 원래 작업 폴더에서 `alpress clear`를 실행하세요.

비공개 제보는 GitHub의 보안 신고 기능이 활성화돼 있으면 해당 기능을 사용하세요. 그 외에는 [AlpRouter 문의 양식](https://alprouter.com/business)에 버전, 운영체제와 합성 예제만 남겨 주세요. 실제 원문, 고객 정보, 인증정보는 보내지 마세요.
