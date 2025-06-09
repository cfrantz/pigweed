# Copyright 2025 The Pigweed Authors
#
# Licensed under the Apache License, Version 2.0 (the "License"); you may not
# use this file except in compliance with the License. You may obtain a copy of
# the License at
#
#     https://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS, WITHOUT
# WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied. See the
# License for the specific language governing permissions and limitations under
# the License.
"""Utility to invoke opentitantool and pipe the output through the detokenizer.
"""

import argparse
import logging
import subprocess
import sys
import tempfile
import threading
import time
import os

from pathlib import Path
from pw_tokenizer import detokenize

_LOG = logging.getLogger(__name__)
_LOG.setLevel(logging.INFO)

try:
    from python.runfiles import runfiles  # type: ignore

    #r = runfiles.Create()
    #_OBJCOPY = r.Rlocation("pw_kernel/tooling/opentitan/riscv32-unknown-elf-objcopy")
    #_OTTO = r.Rlocation("pw_kernel/tooling/opentitan/opentitantool")
    #_PRODKEY = r.Rlocation("pw_kernel/tooling/opentitan/app_prod_ecdsa_p256.der")

    # WTF: why doesn't runfiles location work?
    _OBJCOPY = "../../../../tooling/earlgrey.runfiles/_main/pw_kernel/tooling/opentitan/riscv32-unknown-elf-objcopy"
    _OTTO = "../../../../tooling/earlgrey.runfiles/_main/pw_kernel/tooling/opentitan/opentitantool"
    _PRODKEY = "../../../../tooling/earlgrey.runfiles/_main/pw_kernel/tooling/opentitan/app_prod_ecdsa_p256.der"


except ImportError:
    _LOG.fatal("runfiles could not opentitan resources")


def _parse_args():
    """Parse and return command line arguments."""

    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        '--interface',
        type=str,
        help='opentitantool interface type',
    )
    parser.add_argument(
        '--image',
        type=str,
        help='image file to run',
    )
    return parser.parse_args()


def _detokenizer(
    image: Path, tokenized_file: Path, otto_finished: threading.Event
):
    try:
        detokenizer = detokenize.Detokenizer(image)
        line_buffer = ""
        with open(tokenized_file, 'r', buffering=1) as f:
            while not otto_finished.is_set():
                try:
                    chunk = f.readline()
                    if chunk:
                        # qemu may not write a complete line, so buffer
                        # the chunks until there is a complete line to
                        # pass to the detokenizer.
                        line_buffer += chunk

                        # Use a while loop, as there could also potentially
                        # be multiple lines printed in-between iterations.
                        while '\n' in line_buffer:
                            newline_pos = line_buffer.find('\n') + 1
                            complete_line = line_buffer[:newline_pos]
                            if not complete_line.endswith('\r\n'):
                              complete_line = complete_line.replace('\n', '\r\n')
                            detokenizer.detokenize_text_to_file(
                                complete_line, sys.stdout.buffer
                            )
                            sys.stdout.flush()

                            line_buffer = line_buffer[newline_pos:]
                except BlockingIOError:
                    # If writing to stdout too fast, it's sometimes possible
                    # to get BlockingIOError due to the stdout buffer being
                    # full, so sleep and try again.
                    time.sleep(0.1)

            # detokenize any remaining data in the buffer.
            if line_buffer:
                detokenizer.detokenize_text_to_file(
                    complete_line, sys.stdout.buffer
                )
                sys.stdout.flush()
    except OSError as e:
        print(f"Exception opening file {e}", file=sys.stderr)


def _main(args) -> int:
    # Convert from elf to raw binary:
    raw_bin = f"{args.image}.bin"
    signed_bin = f"{args.image}.signed.bin"

    _LOG.info("Converting to binary: %s", args.image)
    subprocess.check_call([_OBJCOPY, "--output", "binary", args.image, raw_bin])

    _LOG.info("Signing: %s", raw_bin)
    subprocess.check_call([
        _OTTO,
        "image", "manifest", "update",
        "--ecdsa-key", _PRODKEY,
        "--output", signed_bin,
        raw_bin,
    ])

    otto_args = [
        _OTTO,
        "--interface",
        args.interface,
        "--exec",
        f"rescue firmware {signed_bin}",
        "console",
        "--timestamp",
    ]

    _LOG.info("Invoking opentitantool: %s", otto_args)
    with tempfile.NamedTemporaryFile() as f:
        with subprocess.Popen(
            args=otto_args,
            stdout=f,
        ) as proc:
            # Capturing the sub process stdout or stderr and then writing to
            # stdout can cause deadlocks (see
            # https://docs.python.org/3/library/subprocess.html#subprocess.Popen.stderr)
            # due to a write buffer (child process) filling up the pipe
            # buffer before the parent process can consume it.
            # To work around this, write to a temp file, and have the
            # detokenizer poll and detokenize the temp file.
            otto_finished_event = threading.Event()
            stdout_thread = threading.Thread(
                target=_detokenizer,
                args=(Path(args.image), Path(f.name), otto_finished_event),
                daemon=True,
            )
            stdout_thread.start()
            out, err = proc.communicate()
            otto_finished_event.set()
            if out:
                print(out)
            if err:
                print(err)

            return_code = proc.returncode
    stdout_thread.join()

    sys.exit(return_code)


if __name__ == '__main__':
    logging.basicConfig()
    _main(_parse_args())
