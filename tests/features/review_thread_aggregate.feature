Feature: Host-neutral review thread aggregation

  Scenario: A host groups complete and orphaned conversations
    Given a root 1, its reply 2, and orphan 7 replying to missing 999
    When the host aggregates the raw comments through the public review API
    Then the observed roots are 1 and 7
    And root 1 precedes reply 2 in its lossless conversation
    And orphan 7 retains its raw missing-parent metadata
