"""Exercise the research policy with the string values produced by YAML BaseLoader."""

from copy import deepcopy
import unittest

from check_required_ci import validate_research_steps


STEPS = [
    {'uses': 'actions/checkout@v4', 'with': {'fetch-depth': '0', 'persist-credentials': 'false'}},
    {'run': 'python3 -B tools/check_research_registry.py --base "$PR_BASE"',
     'env': {'PR_BASE': '${{ github.event.pull_request.base.sha }}'}},
    {'run': 'python3 -B tools/check_research_transitions.py --base "$PR_BASE" --previous "$PREVIOUS_HEAD"',
     'env': {'PR_BASE': '${{ github.event.pull_request.base.sha }}',
             'PREVIOUS_HEAD': "${{ github.event.pull_request && github.event.before || '' }}"}},
    {'run': "python3 -B -m unittest discover -s tools -p 'test_*research*.py'"},
]


class ResearchRequiredCITests(unittest.TestCase):
    def test_required_checks_accept_other_scope_steps(self):
        steps = deepcopy(STEPS)
        steps.insert(1, {'id': 'classify', 'run': 'classify'})
        self.assertEqual(validate_research_steps(steps), [])

    def test_each_step_must_run_once_and_propagate_failure(self):
        for index in range(len(STEPS)):
            with self.subTest(index=index, change='missing'):
                self.assertTrue(validate_research_steps(STEPS[:index] + STEPS[index + 1:]))
            with self.subTest(index=index, change='duplicate'):
                self.assertTrue(validate_research_steps(STEPS + [STEPS[index]]))
            for key, value in [('if', "steps.classify.outputs.mode == 'full'"), ('continue-on-error', 'true')]:
                with self.subTest(index=index, change=key):
                    steps = deepcopy(STEPS)
                    steps[index][key] = value
                    self.assertTrue(validate_research_steps(steps))

    def test_checkout_must_supply_the_complete_candidate_history(self):
        for depth in (None, '1', '2', '${{ inputs.depth }}'):
            with self.subTest(depth=depth):
                steps = deepcopy(STEPS)
                options = steps[0]['with']
                if depth is None:
                    del options['fetch-depth']
                else:
                    options['fetch-depth'] = depth
                self.assertTrue(validate_research_steps(steps))
        steps = deepcopy(STEPS)
        steps[0]['with']['ref'] = 'main'
        self.assertTrue(validate_research_steps(steps))
        self.assertTrue(validate_research_steps(STEPS[1:] + STEPS[:1]))

    def test_previous_head_is_only_taken_from_pull_requests(self):
        for value in ('${{ github.event.before }}', '${{ github.event.pull_request.head.sha }}', ''):
            with self.subTest(previous=value):
                steps = deepcopy(STEPS)
                steps[2]['env']['PREVIOUS_HEAD'] = value
                self.assertTrue(validate_research_steps(steps))

    def test_registry_and_transition_checks_need_the_actual_base(self):
        for index in (1, 2):
            with self.subTest(index=index):
                steps = deepcopy(STEPS)
                steps[index]['env']['PR_BASE'] = '${{ github.sha }}'
                self.assertTrue(validate_research_steps(steps))

    def test_checks_cannot_be_masked_or_narrowed(self):
        for index in (1, 2, 3):
            with self.subTest(index=index):
                steps = deepcopy(STEPS)
                steps[index]['run'] += ' || true'
                self.assertTrue(validate_research_steps(steps))
        steps = deepcopy(STEPS)
        steps[3]['run'] = steps[3]['run'].replace('test_*research*.py', 'test_check_research_registry.py')
        self.assertTrue(validate_research_steps(steps))


if __name__ == '__main__':
    unittest.main()
