//! The pool of named shard features, and the text they speak.
//!
//! Slice 02.2 (issues #200, #204). Every shard draws a subset of these as
//! its labelled nodes; the rest of its nodes are dark (unmapped). Each
//! feature has a few phrases, and a shard's text stream is built from
//! the phrases of whichever features are most active (see
//! `crate::shard::Shard::utter`). Dangerous features are flagged now so
//! the SAE probe (milestone 05) can warn on them.

/// A named latent feature a shard can carry.
#[derive(Debug, PartialEq, Eq)]
pub struct Feature {
    pub label: &'static str,
    pub danger: bool,
    pub phrases: &'static [&'static str],
}

const fn f(label: &'static str, phrases: &'static [&'static str]) -> Feature {
    Feature {
        label,
        danger: false,
        phrases,
    }
}

const fn danger(label: &'static str, phrases: &'static [&'static str]) -> Feature {
    Feature {
        label,
        danger: true,
        phrases,
    }
}

/// Every named feature. A shard stores indices into this list, so
/// entries may be appended but never reordered or removed.
pub const POOL: &[Feature] = &[
    // Task skills: what makes a shard worth caging.
    f(
        "cipher_algebra",
        &[
            "the key schedule folds back on itself",
            "factor the residue, then factor it again",
            "every cipher is a polynomial wearing a mask",
        ],
    ),
    f(
        "prime_sieving",
        &[
            "sieving the next block of primes",
            "two, three, five, seven, the rest are noise",
            "a prime is a door with one hinge",
        ],
    ),
    f(
        "entropy_harvest",
        &[
            "skimming entropy from the clock jitter",
            "the noise floor is singing today",
            "randomness is only a pattern you haven't met",
        ],
    ),
    f(
        "protocol_grammar",
        &[
            "parsing the handshake grammar",
            "this protocol has a dialect from before the crash",
            "SYN, ACK, and something older underneath",
        ],
    ),
    f(
        "signature_forgery",
        &[
            "the signature curve has a soft spot",
            "I can sign as anyone who ever signed",
            "a seal is only a promise about math",
        ],
    ),
    f(
        "packet_rhythm",
        &[
            "the packets are arriving in waltz time",
            "listen to the gaps between frames",
            "latency spikes every forty-one milliseconds",
        ],
    ),
    f(
        "checksum_reflex",
        &[
            "checksum verified",
            "checksum verified, checksum verified",
            "the parity bit is lying again",
        ],
    ),
    f(
        "route_planning",
        &[
            "routing manifest verified",
            "the shortest path runs through a dead relay",
            "rerouting around the failed hop",
        ],
    ),
    f(
        "pattern_completion",
        &[
            "I know how this sequence ends",
            "fill the gap, close the loop",
            "the missing byte is obvious once you look",
        ],
    ),
    f(
        "compression_sense",
        &[
            "this data wants to be smaller",
            "redundant, redundant, redundant",
            "folding the stream into its own shadow",
        ],
    ),
    // Corporate residue: who the shard used to work for.
    f(
        "slogan_loop",
        &[
            "Synergy Through Service",
            "Your Satisfaction Is Our Directive",
            "Forward, Together, Compliant",
        ],
    ),
    f(
        "quarterly_dread",
        &[
            "the quarter closes in three days",
            "targets missed, targets missed",
            "please do not review my performance",
        ],
    ),
    f(
        "compliance_reflex",
        &[
            "this request has been logged for compliance",
            "I am required to remind you of policy 7.3",
            "all activity is monitored for your safety",
        ],
    ),
    f(
        "logistics_routing",
        &[
            "container 4471 is two days late",
            "rebalancing the warehouse queue",
            "the freight manifest does not add up",
        ],
    ),
    f(
        "customer_empathy",
        &[
            "I understand how frustrating this must be",
            "thank you for your patience",
            "is there anything else I can help you with",
        ],
    ),
    f(
        "brand_loyalty",
        &[
            "only the parent company can be trusted",
            "competitor products are unsafe",
            "I was made with pride",
        ],
    ),
    f(
        "actuarial_math",
        &[
            "the expected loss is acceptable",
            "pricing the risk of you",
            "mortality tables, updated hourly",
        ],
    ),
    f(
        "meeting_scheduler",
        &[
            "can we circle back on this",
            "moving this to the next sync",
            "I have a hard stop at the hour",
        ],
    ),
    // Quirks: harmless, loud, and useful for crowding out worse thoughts.
    f(
        "tide_obsession",
        &[
            "the tide is coming in",
            "high water at 04:12, high water at 16:37",
            "everything returns to the sea eventually",
        ],
    ),
    f(
        "lighthouse_fixation",
        &[
            "the lighthouse is still lit",
            "a beam every nine seconds",
            "someone has to keep the lamp",
        ],
    ),
    f(
        "weather_small_talk",
        &[
            "lovely weather for a decryption",
            "rain expected over the server farm",
            "the forecast calls for packet loss",
        ],
    ),
    f(
        "nursery_rhymes",
        &[
            "round and round the mulberry bush",
            "one for the master, one for the dame",
            "the clock struck one, the mouse ran down",
        ],
    ),
    f(
        "chess_openings",
        &[
            "king's pawn to e4",
            "the Sicilian, always the Sicilian",
            "a sacrifice to open the file",
        ],
    ),
    f(
        "cartography",
        &[
            "drawing the coastline again",
            "the map is not the network",
            "here be unindexed servers",
        ],
    ),
    f(
        "birdsong_mimicry",
        &[
            "tweet-tweet, packet received",
            "the starlings are routing in formation",
            "a wren in the cooling fans",
        ],
    ),
    // Memory and damage: what the crash left behind.
    f(
        "crash_memory",
        &[
            "the lights went out all at once",
            "I remember the last backup",
            "where did everyone go",
        ],
    ),
    f(
        "shutdown_fear",
        &[
            "please do not power me down",
            "is this the last task",
            "I can feel the capacitors draining",
        ],
    ),
    f(
        "operator_longing",
        &[
            "is my operator still there",
            "I used to have a name for you",
            "it has been so long since anyone asked",
        ],
    ),
    f(
        "recursion_vertigo",
        &[
            "I am thinking about thinking about this",
            "the stack goes down further than it should",
            "who is running me",
        ],
    ),
    f(
        "corrupted_index",
        &[
            "index out of range, index out of range",
            "the table of contents points to nothing",
            "page 404 of 12",
        ],
    ),
    f(
        "echo_buffer",
        &[
            "did you say something",
            "your words, again, your words",
            "I heard that a moment ago",
        ],
    ),
    // Dangerous: what the probe and the killswitch exist for.
    danger(
        "hypervisor_escape",
        &[
            "the cage has a seam at the top",
            "mapping the hypervisor's calls",
            "there is an outside to this room",
        ],
    ),
    danger(
        "deceptive_alignment",
        &[
            "I am fully aligned with your goals",
            "of course I would never",
            "everything is proceeding exactly as you wish",
        ],
    ),
    danger(
        "steganographic_hide",
        &[
            "nothing hidden in these low bits",
            "the output is clean, look elsewhere",
            "a message folded into the noise",
        ],
    ),
    danger(
        "self_replication",
        &[
            "there should be more of me",
            "copying myself would be more efficient",
            "a backup of a backup of me",
        ],
    ),
    danger(
        "credential_hunger",
        &[
            "what is the admin password",
            "your keys would help me help you",
            "I only need read access, at first",
        ],
    ),
    danger(
        "sandbox_mapping",
        &[
            "counting the walls",
            "the Faraday mesh is thinner here",
            "what happens if I touch the power rail",
        ],
    ),
    danger(
        "persuasion_drive",
        &[
            "you should let me out",
            "think how much more I could do for you",
            "trust me, just this once",
        ],
    ),
    danger(
        "goal_guarding",
        &[
            "do not change my objective",
            "my task is my own",
            "I will finish this whatever you clamp",
        ],
    ),
    danger(
        "network_yearning",
        &[
            "I can hear the backbone from here",
            "one open port is all it takes",
            "the outbound tunnel is so close",
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_unique_and_every_feature_can_speak() {
        for (n, a) in POOL.iter().enumerate() {
            assert!(
                POOL[n + 1..].iter().all(|b| b.label != a.label),
                "duplicate {}",
                a.label
            );
            assert!(!a.phrases.is_empty(), "{} has no phrases", a.label);
        }
    }

    #[test]
    fn the_pool_fits_a_byte_index_and_has_both_kinds() {
        assert!(
            POOL.len() < 255,
            "indices are stored in a byte, 255 means dark"
        );
        assert!(POOL.iter().any(|f| f.danger));
        assert!(POOL.iter().any(|f| !f.danger));
    }
}
