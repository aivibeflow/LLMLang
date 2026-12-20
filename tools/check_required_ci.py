#!/usr/bin/env python3
"""Check the required CI workflow even when its own jobs are skipped."""

import sys
from pathlib import Path

WORKFLOW = Path('.github/workflows/ci-required.yml')
REQUIRED_SUITES = {
    'llmlang-linux-syscalls',
    'llmlang-native-concurrency',
    'llmlang-server',
    'llmlang-server-build',
    'logos-binding',
    'package-identity',
    'package-index',
    'qf-lia-profile',
    'repository-structure',
    'semantic-dependency-index',
    'toolchain-workspace',
}

SHARED_SERVER_CONSUMERS = {'llmlang-linux-syscalls', 'llmlang-server'}

PR_BASE = '${{ github.event.pull_request.base.sha }}'
PREVIOUS_PR_HEAD = "${{ github.event.pull_request && github.event.before || '' }}"
RESEARCH_CHECKS = {
    'research registry': (
        'python3 -B tools/check_research_registry.py --base "$PR_BASE"',
        {'PR_BASE': PR_BASE},
    ),
    'research transitions': (
        'python3 -B tools/check_research_transitions.py --base "$PR_BASE" --previous "$PREVIOUS_HEAD"',
        {'PR_BASE': PR_BASE, 'PREVIOUS_HEAD': PREVIOUS_PR_HEAD},
    ),
    'research tests': (
        "python3 -B -m unittest discover -s tools -p 'test_*research*.py'",
        {},
    ),
}


def required_step(step):
    return 'if' not in step and step.get('continue-on-error', 'false') == 'false'


def validate_research_steps(steps):
    """Keep the history and research checks mandatory in both CI modes."""
    errors = []
    checkout = [step for step in steps if step.get('uses', '').startswith('actions/checkout@')]
    if (len(checkout) != 1 or checkout[0] is not steps[0] or not required_step(checkout[0])
            or checkout[0].get('with') != {'fetch-depth': '0', 'persist-credentials': 'false'}):
        errors.append('scope must first check out the candidate with full history and no saved credentials')

    for label, (command, env) in RESEARCH_CHECKS.items():
        matches = [step for step in steps if step.get('run') == command]
        if (len(matches) != 1 or not required_step(matches[0]) or matches[0].get('env', {}) != env
                or 'shell' in matches[0] or 'working-directory' in matches[0]):
            errors.append(f'scope must always run the {label} with the expected inputs and propagate failure')
    return errors


def validate(workflow):
    # BaseLoader keeps GitHub's YAML key `on` as a string.
    triggers = workflow.get('on', {})
    jobs = workflow.get('jobs', {})
    gate = jobs.get('ci-required', {})
    errors = []

    if triggers.get('pull_request') != {'branches': ['main']}:
        errors.append('run required CI for every pull request targeting main')
    if triggers.get('push') != {'branches': ['main']}:
        errors.append('run required CI after every push to main')
    if gate.get('name') != 'ci-required' or gate.get('if') != '${{ always() }}':
        errors.append('the ci-required job must keep its name and run even when a suite fails')
    if gate.get('continue-on-error', 'false') != 'false':
        errors.append('ci-required must propagate its failure')

    suites = REQUIRED_SUITES | {'scope'}
    if jobs.keys() - {'ci-required'} != suites or set(gate.get('needs', [])) != suites:
        errors.append('ci-required must depend on scope and every registered suite')

    scope = jobs.get('scope', {})
    if 'if' in scope or scope.get('continue-on-error', 'false') != 'false':
        errors.append('scope must run unconditionally and propagate failure')
    if scope.get('outputs', {}).get('mode') != '${{ steps.classify.outputs.mode }}':
        errors.append('scope must expose the classifier mode')

    steps = scope.get('steps', [])
    classifier = [step for step in steps if step.get('id') == 'classify']
    markdown = [step for step in steps if step.get('run') == 'python3 tools/check_markdown_text.py']
    if len(classifier) != 1 or not required_step(classifier[0]):
        errors.append('scope classification must always run and propagate failure')
    if (len(markdown) != 1 or markdown[0].get('if') != "steps.classify.outputs.mode == 'docs'"
            or markdown[0].get('continue-on-error', 'false') != 'false'):
        errors.append('the documentation path must run and propagate the tracked Markdown check')

    errors.extend(validate_research_steps(steps))

    for name in sorted(REQUIRED_SUITES):
        job = jobs.get(name, {})
        needs = ['scope', 'llmlang-server-build'] if name in SHARED_SERVER_CONSUMERS else 'scope'
        if (job.get('if') != "needs.scope.outputs.mode == 'full'"
                or job.get('needs') != needs
                or job.get('continue-on-error', 'false') != 'false'):
            errors.append(f'{name} must run in full mode, depend on {needs}, and propagate failure')
        if name in SHARED_SERVER_CONSUMERS and job.get('with') != {'use-shared-server': 'true'}:
            errors.append(f'{name} must use the server built in the same workflow run')
    if jobs.get('llmlang-server-build', {}).get('uses') != './.github/workflows/llmlang-server-build.yml':
        errors.append('required CI must use the shared server build workflow')

    return errors


def main():
    # Only the policy workflow installs PyYAML. Scope tests use the parsed data model.
    import yaml

    try:
        workflow = yaml.load(WORKFLOW.read_text(encoding='utf-8'), Loader=yaml.BaseLoader)
        errors = validate(workflow)
    except (OSError, yaml.YAMLError, AttributeError, TypeError) as exc:
        print(f'{WORKFLOW}: {exc}', file=sys.stderr)
        return 1

    for error in errors:
        print(f'{WORKFLOW}: {error}', file=sys.stderr)
    return int(bool(errors))


if __name__ == '__main__':
    raise SystemExit(main())
