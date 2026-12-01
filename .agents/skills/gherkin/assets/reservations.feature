Feature: Reserve library books for pickup

  Background:
    Given these books are available for pickup:
      | title            | copies |
      | The Glass Garden | 2      |
      | River Atlas      | 1      |

  Rule: A reservation is confirmed only when all requested copies are available

    Scenario Outline: Reserve <requested> copies when 2 are available
      When a patron requests a quantity of <requested> for "The Glass Garden"
      Then the reservation is <status>
      And the available quantity of "The Glass Garden" is <remaining>

      Examples:
        | requested | status    | remaining |
        | 1         | confirmed | 1         |
        | 2         | confirmed | 0         |
        | 3         | refused   | 2         |

  Rule: The confirmation preserves the pickup instructions verbatim

    Scenario: Preserve the patron's multiline pickup instructions
      When a patron requests 1 copy of "River Atlas" with this pickup note:
        """
        Hold at the side desk.
        Please keep the map flat.
        """
      Then the pickup confirmation reads:
        """
        Reserved 1 copy of River Atlas.
        Pickup note:
        Hold at the side desk.
        Please keep the map flat.
        """
