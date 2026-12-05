#!/usr/bin/env python3
# Licensed to the Apache Software Foundation (ASF) under one
# or more contributor license agreements.  See the NOTICE file
# distributed with this work for additional information
# regarding copyright ownership.  The ASF licenses this file
# to you under the Apache License, Version 2.0 (the
# "License"); you may not use this file except in compliance
# with the License.  You may obtain a copy of the License at
#
#   http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing,
# software distributed under the License is distributed on an
# "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
# KIND, either express or implied.  See the License for the
# specific language governing permissions and limitations
# under the License.

import argparse
import os
import random


def main() -> None:
    parser = argparse.ArgumentParser(description="Generate deterministic graph CSV dataset")
    parser.add_argument("--vertices", type=int, default=1000)
    parser.add_argument("--edges", type=int, default=5000)
    parser.add_argument("--seed", type=int, default=20261205)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()

    rng = random.Random(args.seed)
    os.makedirs(args.out, exist_ok=True)

    with open(os.path.join(args.out, "persons.csv"), "w", encoding="utf-8", newline="\n") as vf:
        vf.write("id,name,age\n")
        for idx in range(args.vertices):
            vf.write(f"p{idx},user_{idx},{18 + (idx % 60)}\n")

    with open(os.path.join(args.out, "knows.csv"), "w", encoding="utf-8", newline="\n") as ef:
        ef.write("src,dst,weight\n")
        for _ in range(args.edges):
            s = rng.randrange(args.vertices)
            d = rng.randrange(args.vertices)
            w = round(rng.uniform(0.1, 1.0), 4)
            ef.write(f"p{s},p{d},{w}\n")


if __name__ == "__main__":
    main()
