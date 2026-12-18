"""Select the exact distribution uploads from successful jobs in this release run."""
import json
import os
import re
import subprocess
from datetime import datetime
from pathlib import Path


def select_packages(targets, jobs, artifacts, run_id, revision, attempt):
    # Reusable CI job names as exposed by the Release workflow's run API.
    names = {}
    for target in targets:
        runner, triple, platform = (target[key] for key in ('runner', 'target', 'platform'))
        job = 'package-macos' if platform.startswith('macos-') else 'package'
        names[f'build / {job} ({runner}, {triple}, {platform})'] = platform

    histories = {name: {} for name in names}
    for job in jobs:
        if job['name'] not in histories:
            continue
        history = histories[job['name']]
        job_attempt = job['run_attempt']
        if (job['run_id'] != run_id or job['head_sha'] != revision
                or not 1 <= job_attempt <= attempt or job_attempt in history):
            raise ValueError(f"Unexpected or ambiguous package job: {job['name']}")
        history[job_attempt] = job

    selected = []
    for name, platform in names.items():
        history = histories[name]
        latest = history.get(attempt)
        if not latest or latest['status'] != 'completed' or latest['conclusion'] != 'success':
            raise ValueError(f'Package job did not succeed in attempt {attempt}: {name}')

        # Carried jobs get new IDs and creation times, but keep the original
        # execution times, runner and step results. Follow that chain back.
        original = latest
        while datetime.fromisoformat(original['created_at']) > datetime.fromisoformat(original['started_at']):
            previous = history.get(original['run_attempt'] - 1)
            fields = ('status', 'conclusion', 'started_at', 'completed_at', 'runner_id', 'steps')
            if not previous or any(previous[field] != original[field] for field in fields):
                raise ValueError(f'Cannot trace the successful package job: {name}')
            original = previous
        if not original['runner_id'] or not any(
            step['name'] == 'Upload distributions' and step['conclusion'] == 'success'
            for step in original['steps']
        ):
            raise ValueError(f'Package job did not upload its distribution: {name}')

        artifact_name = f"dist-{platform}-attempt-{original['run_attempt']}"
        matches = [artifact for artifact in artifacts if artifact['name'] == artifact_name]
        if len(matches) != 1:
            raise ValueError(f'Missing or ambiguous distribution artifact: {artifact_name}')
        [artifact] = matches
        owner = artifact['workflow_run']
        if (artifact['expired'] or artifact['id'] <= 0 or artifact['size_in_bytes'] <= 0
                or not re.fullmatch(r"sha256:[0-9a-f]{64}", artifact['digest'] or '')
                or owner['id'] != run_id or owner['head_sha'] != revision):
            raise ValueError(f'Invalid distribution artifact: {artifact_name}')
        selected.append(artifact['id'])

    if not selected or len(set(selected)) != len(selected):
        raise ValueError('Expected a unique distribution artifact for each supported platform')
    return selected


def main():
    run_id = int(os.environ['GITHUB_RUN_ID'])
    revision = os.environ['GITHUB_SHA']
    attempt = int(os.environ['GITHUB_RUN_ATTEMPT'])
    endpoint = f"repos/{os.environ['GITHUB_REPOSITORY']}/actions/runs/{run_id}"

    def list_run_items(field, query):
        pages = json.loads(subprocess.check_output(
            ['gh', 'api', '--paginate', '--slurp', f'{endpoint}/{field}?per_page=100{query}'],
            timeout=60,
        ))
        return [item for page in pages for item in page[field]]

    targets = json.loads(Path('.github/native-targets.json').read_text(encoding='utf-8'))['include']
    jobs = list_run_items('jobs', '&filter=all')
    artifacts = list_run_items('artifacts', '')
    ids = select_packages(targets, jobs, artifacts, run_id, revision, attempt)
    print('artifact-ids=' + ','.join(map(str, ids)))


if __name__ == '__main__':
    main()
