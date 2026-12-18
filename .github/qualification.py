"""Fail closed on required CI outcomes; ordinary unchanged-core mutations are optional."""
import json
import os
import sys


REQUIRED_JOBS = ('lint', 'domain', 'matrix', 'icons', 'native', 'callback-benchmark', 'package', 'package-macos', 'mutation', 'native-graphical-linux', 'native-graphical-windows')


def require(results, release, core_changed):
    if set(results) != set(REQUIRED_JOBS):
        raise ValueError('required job set differs from qualification contract')
    for name, job in results.items():
        optional = name == 'mutation' and release == 'false' and core_changed == 'false'
        if job['result'] != 'success' and not (optional and job['result'] == 'skipped'):
            raise ValueError(f"{name}: required result is {job['result']}")


def test():
    import unittest
    from pathlib import Path

    class Qualification(unittest.TestCase):
        def test_every_required_failure_and_skip_blocks(self):
            good = {name: {'result': 'success'} for name in REQUIRED_JOBS}
            require(good, 'true', 'true')
            for name in REQUIRED_JOBS:
                for state in ['failure', 'cancelled', 'skipped']:
                    with self.subTest(name=name, state=state), self.assertRaises(ValueError):
                        require({**good, name: {'result': state}}, 'true', 'true')
            optional = {**good, 'mutation': {'result': 'skipped'}}
            require(optional, 'false', 'false')
            with self.assertRaises(ValueError):
                require({}, 'true', 'true')

        def test_only_explicit_ordinary_unchanged_core_permits_skipping(self):
            import subprocess

            results = {name: {'result': 'success'} for name in REQUIRED_JOBS}
            results['mutation'] = {'result': 'skipped'}
            for release, changed, expected in [
                ('false', 'false', 0),
                ('false', 'true', 1),
                ('false', '', 1),
                ('false', 'typo', 1),
                ('false', 'FALSE', 1),
                ('false', ' false ', 1),
                ('true', 'false', 1),
                ('true', '', 1),
                ('', 'false', 1),
                ('typo', 'false', 1),
            ]:
                with self.subTest(release=release, changed=changed):
                    result = subprocess.run(
                        [sys.executable, '-B', __file__],
                        env={**os.environ, 'RESULTS': json.dumps(results),
                             'RELEASE': release, 'CORE_CHANGED': changed},
                        capture_output=True, text=True,
                    )
                    self.assertEqual(result.returncode, expected, result.stderr)
                    if expected:
                        self.assertIn('mutation: required result is skipped', result.stderr)

        def test_workflow_uses_the_validated_decision(self):
            import re
            import subprocess

            workflow = Path('.github/workflows/ci.yml').read_text()
            step = re.search(
                r'      - name: Detect changes to core mutation inputs\n(.*?)(?=^  \S)',
                workflow, re.M | re.S,
            )[1]
            self.assertIn('id: changes', step)
            validate = step.partition('          case ')[2]
            validate = 'case ' + '\n'.join(line.removeprefix('          ') for line in validate.splitlines())
            for decision in ['core-changed=false', 'core-changed=true', '', 'core-changed=typo', 'core-changed=FALSE']:
                with self.subTest(decision=decision):
                    result = subprocess.run(
                        ['bash', '-eu', '-c', validate, 'validate'],
                        env={**os.environ, 'decision': decision, 'GITHUB_OUTPUT': '/dev/stdout'},
                        capture_output=True, text=True,
                    )
                    valid = decision in ('core-changed=false', 'core-changed=true')
                    self.assertEqual(result.returncode, 0 if valid else 1, result.stderr)
                    self.assertEqual(result.stdout, decision + '\n' if valid else '')
            self.assertIn("core-changed: ${{ steps.changes.outputs.core-changed || 'true' }}", workflow)
            self.assertIn("(inputs.release || needs.lint.outputs.core-changed == 'true')", workflow)
            self.assertIn("RELEASE: ${{ inputs.release && 'true' || 'false' }}", workflow)
            self.assertIn('CORE_CHANGED: ${{ needs.lint.outputs.core-changed }}', workflow)

        def test_core_mutation_inputs_distinguish_desktop_and_core_changes(self):
            from copy import deepcopy
            from core_mutation import locked_core, manifest_inputs, workflow_inputs

            registry = "registry+https://github.com/rust-lang/crates.io-index"
            records = [
                {"name": "auditorylab-core", "version": "1.0.0", "dependencies": ["fft"]},
                {"name": "fft", "version": "1.0.0", "source": registry,
                 "checksum": "fft-original", "dependencies": ["complex 1.0.0"]},
                {"name": "complex", "version": "1.0.0", "source": registry,
                 "checksum": "complex-original"},
                {"name": "slint", "version": "1.0.0", "source": registry},
            ]

            def locked(records):
                return locked_core({"version": 4, "package": records})

            original = locked(records)
            updated = deepcopy(records)
            updated[3]["version"] = "1.0.1"
            self.assertEqual(original, locked(updated))
            updated[2]["checksum"] = "complex-changed"
            self.assertNotEqual(original, locked(updated))
            updated[2].pop("source")
            with self.assertRaisesRegex(ValueError, "external path dependency"):
                locked(updated)
            with self.assertRaisesRegex(ValueError, "Ambiguous locked dependency fft"):
                locked([*records, {**records[1], "version": "2.0.0"}])

            manifest = {
                "workspace": {"dependencies": {"renamed": {"package": "fft"}, "slint": "1.0.0"}},
                "patch": {"crates-io": {"desktop-fork": {"path": "third_party/desktop"}}},
                "profile": {"mutants": {"debug": False}},
            }
            core = {"target": {"cfg(unix)": {"dev-dependencies": {"renamed": {"workspace": True}}}}}

            def project(manifest):
                return manifest_inputs(deepcopy(manifest), core, original[1])

            updated = deepcopy(manifest)
            updated["workspace"]["dependencies"]["slint"] = "1.0.1"
            updated["patch"]["crates-io"].clear()
            self.assertEqual(project(manifest), project(updated))
            updated["workspace"]["dependencies"]["renamed"]["features"] = ["fast"]
            self.assertNotEqual(project(manifest), project(updated))
            updated = deepcopy(manifest)
            updated["patch"]["crates-io"]["other-name"] = {"package": "complex", "path": "local"}
            self.assertNotEqual(project(manifest), project(updated))
            updated = deepcopy(manifest)
            updated["profile"]["mutants"]["debug"] = True
            self.assertNotEqual(project(manifest), project(updated))

            workflow = "env:\n  RUST_BACKTRACE: '1'\njobs:\n  lint:\n    steps: []\n  mutation:\n    runs-on: ubuntu-24.04\n"
            self.assertEqual(workflow_inputs(workflow), workflow_inputs(workflow.replace("steps: []", "steps: [lint]")))
            self.assertNotEqual(workflow_inputs(workflow), workflow_inputs(workflow.replace("'1'", "'0'")))
            self.assertNotEqual(workflow_inputs(workflow), workflow_inputs(workflow.replace("24.04", "22.04")))

        def test_release_package_selection_follows_each_successful_job(self):
            from copy import deepcopy
            from release_artifacts import select_packages

            targets = [
                {'runner': 'macos-15', 'target': 'aarch64-apple-darwin', 'platform': 'macos-aarch64'},
                {'runner': 'ubuntu-22.04', 'target': 'x86_64-unknown-linux-gnu', 'platform': 'linux-x86_64'},
            ]
            revision = 'a' * 40
            mac = {
                'id': 1, 'run_id': 9, 'head_sha': revision, 'run_attempt': 1,
                'name': 'build / package-macos (macos-15, aarch64-apple-darwin, macos-aarch64)',
                'status': 'completed', 'conclusion': 'success', 'runner_id': 29,
                'created_at': '2026-12-18T00:00:00Z', 'started_at': '2026-12-18T00:02:00Z',
                'completed_at': '2026-12-18T00:40:00Z',
                'steps': [{'name': 'Upload distributions', 'conclusion': 'success'}],
            }
            mac_carried = {**mac, 'id': 3, 'run_attempt': 2, 'created_at': '2026-12-18T01:00:00Z'}
            linux = {
                **mac, 'id': 4, 'run_attempt': 2,
                'name': 'build / package (ubuntu-22.04, x86_64-unknown-linux-gnu, linux-x86_64)',
                'created_at': '2026-12-18T01:00:00Z', 'started_at': '2026-12-18T01:01:00Z',
                'completed_at': '2026-12-18T01:10:00Z',
            }
            jobs = [mac_carried, linux, mac]
            artifacts = [
                {
                    'id': id_, 'name': name, 'digest': f"sha256:{'b' * 64}", 'size_in_bytes': 456,
                    'expired': False, 'workflow_run': {'id': 9, 'head_sha': revision},
                }
                for id_, name in [
                    (101, 'dist-macos-aarch64-attempt-1'), (102, 'dist-linux-x86_64-attempt-2'),
                    (103, 'dist-linux-x86_64-attempt-1'),
                ]
            ]

            def select(job_list=jobs, uploads=artifacts):
                return select_packages(targets, job_list, uploads, 9, revision, 2)

            self.assertEqual(select(), [101, 102])
            for job_list, message in [
                ([mac_carried, linux], 'Cannot trace'),
                ([{**mac_carried, 'runner_id': 31}, linux, mac], 'Cannot trace'),
                ([mac_carried, {**linux, 'conclusion': 'failure'}, mac], 'did not succeed'),
                ([mac_carried, {**linux, 'steps': []}, mac], 'did not upload'),
                ([*jobs, mac_carried], 'ambiguous package job'),
            ]:
                with self.subTest(message=message), self.assertRaisesRegex(ValueError, message):
                    select(job_list)
            for changes, index in [
                ({'expired': True}, 0), ({'digest': None}, 1),
                ({'workflow_run': {'id': 10, 'head_sha': revision}}, 0),
                ({'workflow_run': {'id': 9, 'head_sha': 'f' * 40}}, 0),
            ]:
                with self.subTest(changes=changes), self.assertRaisesRegex(ValueError, 'Invalid distribution'):
                    bad = deepcopy(artifacts)
                    bad[index].update(changes)
                    select(uploads=bad)
            with self.assertRaisesRegex(ValueError, 'Missing or ambiguous'):
                select(uploads=[artifacts[0], artifacts[2]])
            with self.assertRaisesRegex(ValueError, 'Missing or ambiguous'):
                select(uploads=[*artifacts, artifacts[1]])

        def test_callback_benchmark_runs_only_in_its_required_native_jobs(self):
            import re
            import subprocess

            text = Path('.github/workflows/ci.yml').read_text()
            matrix_script = re.search(
                r"          python3 - <<'PYTHON' >> \"\$GITHUB_OUTPUT\"\n(.*?)^          PYTHON$",
                text, re.M | re.S,
            )[1]
            result = subprocess.check_output(
                [sys.executable, '-B', '-c', '\n'.join(line.removeprefix('          ')
                                                      for line in matrix_script.splitlines())],
                text=True,
            )
            outputs = dict(line.split('=', 1) for line in result.splitlines())
            self.assertEqual(
                [(target['platform'], target['runner']) for target in json.loads(outputs['callback'])['include']],
                [('macos-aarch64', 'macos-15'), ('linux-x86_64', 'ubuntu-22.04')],
            )
            blocks = dict(re.findall(r'^  ([a-z-]+):\n(.*?)(?=^  [a-z-]+:|\Z)', text, re.M | re.S))
            command = 'cargo test -p auditorylab-app --profile dist --locked callback_cost -- --ignored --nocapture'
            self.assertEqual(text.count(command), 1)
            self.assertIn(command, blocks['callback-benchmark'])
            self.assertIn('needs.matrix.outputs.callback', blocks['callback-benchmark'])

        def test_icon_failure_is_local_to_macos_packaging_and_blocks_release(self):
            # Inspect the actual declared dependency edges, not a second graph.
            text = Path('.github/workflows/ci.yml').read_text()
            import re
            blocks = dict(re.findall(r'^  ([a-z-]+):\n(.*?)(?=^  [a-z-]+:|\Z)', text, re.M | re.S))
            for name in ['native', 'callback-benchmark', 'package', 'mutation', 'lint', 'domain']:
                needs = re.search(r'^    needs: (.+)$', blocks[name], re.M)
                self.assertNotIn('icons', needs[1] if needs else '')
            self.assertIn('needs: [matrix, icons]', blocks['package-macos'])
            # Simulate GitHub's failed prerequisite -> skipped consumer result.
            result = {name: {'result': 'success'} for name in REQUIRED_JOBS}
            result['icons']['result'] = 'failure'
            result['package-macos']['result'] = 'skipped'
            with self.assertRaisesRegex(ValueError, 'icons'):
                require(result, 'true', 'true')
            self.assertIn('needs: [' + ', '.join(REQUIRED_JOBS) + ']', blocks['required'])
            self.assertIn('needs: [check, build]', Path('.github/workflows/release.yml').read_text())

    suite = unittest.defaultTestLoader.loadTestsFromTestCase(Qualification)
    if not unittest.TextTestRunner().run(suite).wasSuccessful():
        raise SystemExit(1)


if __name__ == '__main__':
    if sys.argv[1:] == ['--test']:
        test()
    elif not sys.argv[1:]:
        require(json.loads(os.environ['RESULTS']), os.environ['RELEASE'], os.environ['CORE_CHANGED'])
    else:
        raise SystemExit('usage: qualification.py [--test]')
